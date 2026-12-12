//! The reader's library: shelves, bookmarks, private tags, reading statuses,
//! saved views, storage and update checks (spec §16 as the plan numbers it;
//! §14 in the spec text).
//!
//! ```text
//! GET/POST               /shelves
//! GET/PATCH/DELETE       /shelves/:id
//! POST/DELETE            /shelves/:id/items/:libraryItemId
//! GET                    /shelves/following
//! GET                    /library/because-you-shelved
//! POST/DELETE            /shelves/:id/follow
//! GET/POST               /bookmarks
//! GET/PATCH/DELETE       /bookmarks/:id
//! GET                    /library/items?<filters>            envelope
//! GET/PUT/DELETE         /library/items/:id/tags[/:tag]
//! PUT/DELETE             /library/items/:id/status
//! GET                    /library/items/:id/body?unit=<source unit key>&offset=<chars>
//! GET                    /saved-views/by-slug/:slug
//! PUT                    /saved-views/:id/slug
//! GET/POST               /saved-views
//! GET/PATCH/DELETE       /saved-views/:id
//! POST                   /saved-views/:id/runs
//! POST                   /library/updates/check              → 202 + job
//! GET                    /library/storage
//! ```
//!
//! # What this module is careful about
//!
//! * **The account on the session is the only account these handlers mention.**
//!   No route takes an account identifier, and every read and write goes through
//!   a `darkhold_db::library` function that is itself scoped by account. A path
//!   identifier is therefore an *additional* condition, never the condition.
//! * **A private tag is served through its own table and never joined out.** The
//!   only query here that is not account-scoped is the public bookmark list,
//!   which is `is_public`-filtered in SQL, and it returns no shelf, tag or
//!   reading status — those are not fields on a bookmark.
//! * **A batch answers per item.** Spec §14.3 fixes the shape
//!   `{"succeeded": [...], "failed": [{"id": …, "code": …}]}` and the plan's
//!   third pitfall is that one boolean is not an answer. `BatchOutcome` is that
//!   shape, and [`BatchOutcome::summary`] is the sentence the interface shows.
//! * **The update check is a job.** It reads the network once per item, so it
//!   answers `202` with a job id rather than holding the request open (spec
//!   §14.1).

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{json, Value};

use darkhold_db::library::status_json;
use darkhold_db::storage::BlobStore;
use darkhold_db::{imports, jobs, library};
use darkhold_domain::library::{
    normalise_tag, BatchOutcome, LibraryQuery, LibrarySort, ReadingStatus, ViewScope,
    SUBJECT_LIBRARY_ITEM,
};
use darkhold_domain::AppError;

use axum::response::IntoResponse;

use crate::auth::{RequireActorScoped, RequireSession};
use crate::http::{ApiError, ApiResult};
use std::collections::BTreeMap;

use crate::state::AppState;
use darkhold_domain::api_scopes::Scope;

/// The per-account routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/shelves", get(list_shelves).post(create_shelf))
        .route(
            "/shelves/{id}",
            get(get_shelf).patch(patch_shelf).delete(delete_shelf_route),
        )
        .route(
            "/shelves/{id}/items/{item_id}",
            post(add_to_shelf).delete(remove_from_shelf),
        )
        // Following a shelf (M64-11). The static segment has to be declared beside `/shelves/{id}`; axum matches a literal
        // segment before a parameter, so `/shelves/following` never reaches `get_shelf`.
        .route("/shelves/following", get(list_followed_shelves))
        // M64-11: the surface the registry calls `library.because_you_shelved`.
        .route("/library/because-you-shelved", get(because_you_shelved))
        .route(
            "/shelves/{id}/follow",
            get(is_following).post(follow_shelf).delete(unfollow_shelf),
        )
        .route("/bookmarks", get(list_bookmarks).post(create_bookmark))
        .route(
            "/bookmarks/{id}",
            get(get_bookmark)
                .patch(patch_bookmark)
                .delete(delete_bookmark_route),
        )
        // M70-13: `series_recs::next_entries` had six store tests and no route, so a reader could not ask
        // "what is next in the series I am reading". Beside `/library/unfinished`, because it is the same kind of
        // answer: a shelf of the caller's own state.
        .route("/library/series/next", get(next_in_series_shelf))
        .route("/library/items", get(query_library_items))
        .route("/library/items/{id}/tags", get(list_item_tags))
        .route(
            "/library/items/{id}/tags/{tag}",
            put(add_item_tag).delete(remove_item_tag),
        )
        .route(
            "/library/items/{id}/status",
            get(read_status).put(set_status).delete(clear_status),
        )
        // Row 264: the stored body of one imported section. The anchor is required by the handler.
        .route("/library/items/{id}/body", get(read_item_body))
        .route("/saved-views", get(list_views).post(create_view))
        .route("/saved-views/by-slug/{slug}", get(get_saved_view_by_slug))
        .route(
            "/saved-views/{id}/slug",
            axum::routing::put(set_saved_view_slug),
        )
        .route(
            "/saved-views/{id}",
            get(get_view).patch(patch_view).delete(delete_view_route),
        )
        .route("/saved-views/{id}/runs", post(record_view_run))
        // W5 task 6: the same diff, run by the server, so an alert does not require the reader to be
        // watching. A sweep of every saved view the caller owns; the report says what was checked and what
        // was skipped rather than answering "ok".
        .route("/alerts/run", post(run_alerts))
        // M45-72: the shelves as one document, with the query behind each — a shelf whose query is not
        // published is a taste nobody can argue with.
        .route("/shelf-documents", get(shelf_documents))
        .route("/library/updates/check", post(start_update_check))
        .route("/library/storage", get(storage_usage))
        .route("/library/items/batch", post(batch_remove_items))
        // M70-13: four reads the store had and no route did.
        .route("/library/status-counts", get(reading_status_counts))
        .route("/library/tags", get(tags_for_account))
        .route("/bookmarks/count", get(bookmark_count))
        .route("/library/items/{id}/shelves", get(item_shelves))
        .route("/library/updates", get(update_checks_since))
        .route("/library/items/{id}/updates", get(item_latest_update))
        // The one read in this module that is not scoped to the caller: `public_bookmarks_for` filters on
        // `is_public`, and that predicate is the whole security story. Anonymous audience, so no session extractor.
        .route("/works/{id}/bookmarks/public", get(public_bookmarks))
}

// ---------------------------------------------------------------------------
// Query-string parsing
// ---------------------------------------------------------------------------

/// The library listing's query string.
///
/// A DTO rather than `Query<LibraryQuery>` because a repeated key
/// (`?tags=a&tags=b`) is not something `serde_urlencoded` can express, and
/// `LibraryQuery` is also the shape stored in a saved view — so asking it to
/// parse a URL would make the stored form depend on the transport. Filters here
/// are comma-separated (`?tags=wip,read%20later`), which is unambiguous for tags
/// because [`normalise_tag`] collapses whitespace and the comma is not a
/// character a tag keeps.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LibraryItemsParams {
    /// Comma-separated shelf names.
    shelves: Option<String>,
    /// Comma-separated private tag names.
    tags: Option<String>,
    /// Comma-separated reading statuses.
    statuses: Option<String>,
    /// A source key.
    source: Option<String>,
    /// An RFC 3339 lower bound on the source's own update time.
    updated_since: Option<String>,
    /// One of `recent`, `title`, `updated`, `words`, `position`.
    sort: Option<String>,
    /// Opaque cursor from a previous page.
    cursor: Option<String>,
    /// Page size.
    limit: Option<i64>,
}

/// Split a comma-separated filter value.
///
/// Empty segments are dropped so a trailing comma is not an empty filter that
/// matches nothing — which would look like a bug in the reader's own query.
fn split_filter(value: Option<&String>) -> Vec<String> {
    value
        .map(|raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

impl LibraryItemsParams {
    /// Build the domain query, refusing values this build does not know.
    ///
    /// An unrecognised status is a validation failure rather than a silently
    /// dropped filter: dropping it would answer a different question than the
    /// one asked, and the reader would see items they had excluded.
    fn into_query(self) -> Result<LibraryQuery, ApiError> {
        let mut statuses = Vec::new();
        for raw in split_filter(self.statuses.as_ref()) {
            let status = ReadingStatus::parse(&raw).ok_or_else(|| {
                ApiError(AppError::Validation {
                    message: format!("`{raw}` is not a reading status this build knows"),
                    field_errors: Default::default(),
                })
            })?;
            statuses.push(status);
        }
        let tags = split_filter(self.tags.as_ref())
            .iter()
            .map(|raw| {
                normalise_tag(raw).ok_or_else(|| {
                    ApiError(AppError::Validation {
                        message: format!("`{raw}` is not a usable tag"),
                        field_errors: Default::default(),
                    })
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(LibraryQuery {
            shelves: split_filter(self.shelves.as_ref()),
            tags,
            statuses,
            source: self.source.filter(|s| !s.trim().is_empty()),
            updated_since: self.updated_since.filter(|s| !s.trim().is_empty()),
            sort: self
                .sort
                .as_deref()
                .map_or_else(LibrarySort::default, LibrarySort::parse),
        })
    }
}

/// The default page size.
const PAGE: i64 = 50;

/// The longest a shelf name may be, in characters.
const MAX_SHELF_NAME_CHARS: usize = 80;

/// Encode a page offset as the opaque cursor spec §3.3 asks for.
///
/// An offset, not a key. The listing can be sorted five ways and filtered on
/// five facets, and a keyset cursor would have to be re-derived for each
/// combination — so the cursor is a page number the client holds and does not
/// read, which is all the spec asks of it ("opaque"). The cost is that an
/// insert between two pages can repeat or skip one row, which is the same cost
/// every offset listing has.
fn encode_cursor(offset: i64) -> String {
    BASE64.encode(format!("o:{offset}"))
}

/// Read a cursor back, refusing anything this build did not write.
fn decode_cursor(raw: &str) -> Result<i64, ApiError> {
    let decoded = BASE64
        .decode(raw)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| text.strip_prefix("o:").map(str::to_owned))
        .and_then(|digits| digits.parse::<i64>().ok())
        .filter(|offset| *offset >= 0)
        .ok_or_else(|| {
            ApiError(AppError::Validation {
                message: "that cursor was not issued by this server".to_owned(),
                field_errors: Default::default(),
            })
        })?;
    Ok(decoded)
}

// ---------------------------------------------------------------------------
// Shelves
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct ShelfBody {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    is_public: Option<bool>,
}

fn shelf_json(shelf: &library::Shelf, item_count: Option<i64>) -> serde_json::Value {
    serde_json::json!({
        "id": shelf.id,
        "name": shelf.name,
        "description": shelf.description,
        "is_public": shelf.is_public,
        "position": shelf.position,
        "item_count": item_count,
        "created_at": shelf.created_at,
        "updated_at": shelf.updated_at,
        "version": shelf.version,
    })
}

/// The reader's shelves.
async fn list_shelves(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<Json<serde_json::Value>> {
    let account = user.account_id.to_string();
    let shelves = library::shelves_for(state.db(), &account).await?;
    let mut items = Vec::with_capacity(shelves.len());
    for shelf in &shelves {
        let count = library::shelf_item_ids(state.db(), &account, &shelf.id)
            .await
            .map(|ids| i64::try_from(ids.len()).unwrap_or(i64::MAX))?;
        items.push(shelf_json(shelf, Some(count)));
    }
    Ok(Json(serde_json::json!({
        "items": items,
        "next_cursor": null,
    })))
}

/// Make a shelf.
async fn create_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Json(body): Json<ShelfBody>,
) -> ApiResult<(StatusCode, Json<serde_json::Value>)> {
    let name = read_shelf_name(&body.name)?;
    let shelf = library::create_shelf(
        state.db(),
        &user.account_id.to_string(),
        &name,
        body.description.as_deref().unwrap_or(""),
        body.is_public.unwrap_or(false),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(shelf_json(&shelf, Some(0)))))
}

/// Works other readers shelved alongside this reader's shelves (surface `library.because_you_shelved`).
///
/// The route is the surface: it reads that surface's configured set, so an operator override changes what this returns, and an
/// empty shelf gives an empty page rather than a refusal — "you have not shelved anything yet" is a true answer about the reader,
/// while a `404` would say the surface does not exist.
async fn because_you_shelved(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<Json<serde_json::Value>> {
    use crate::routes::discovery::enabled_engines_for_bucket;
    let account = user.account_id.to_string();
    let engines = enabled_engines_for_bucket(&state, "library.because_you_shelved", None);

    let mut works = Vec::new();
    if engines.is_empty() || engines.contains("co_shelving") {
        let ids =
            darkhold_db::discovery::co_shelving_recommendations(state.db(), &account, 40).await?;
        // Position, not a share of anything: `co_shelving_recommendations` orders by how many public shelves carry both works,
        // and the strongest recommendation is the first. Scaling to `0..=1` here would invent a similarity the query does not
        // compute — this surface says "because you shelved", and the order is the whole of its claim.
        let total = ids.len().max(1) as f64;
        let scored: Vec<(String, f64)> = ids
            .into_iter()
            .enumerate()
            .map(|(index, id)| (id.to_string(), 1.0 - (index as f64 / total)))
            .collect();
        works = darkhold_db::reader_surface::works_by_score(state.db(), scored).await?;
    }

    let works = crate::surface_gravity::apply(
        &state,
        "library.because_you_shelved",
        works,
        Some(user.account_id),
        user.pseud_id,
    )
    .await;
    Ok(Json(serde_json::json!({
        "works": works,
        "next_cursor": null,
    })))
}

/// The shelves this reader follows.
async fn list_followed_shelves(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<Json<serde_json::Value>> {
    let shelves =
        darkhold_db::shelf_follows::followed_shelves(state.db(), &user.account_id.to_string())
            .await?;
    Ok(Json(serde_json::json!({
        "items": shelves,
        "next_cursor": null,
    })))
}

/// Follow a shelf another reader published.
///
/// Refusals name what the caller can act on: a shelf they cannot see is `404` (it is not their business whether it exists), their
/// own shelf is `422` naming that, and an unpublished shelf is `422` naming publicity — the last two because a reader who owns the
/// list can fix both, and "not found" for a shelf they can see in their own sidebar would be a lie they could disprove.
async fn follow_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    use darkhold_db::shelf_follows::FollowRefusal;
    let account = user.account_id.to_string();
    match darkhold_db::shelf_follows::follow(state.db(), &account, &id).await? {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(FollowRefusal::NotFound) => Err(ApiError(AppError::NotFound { resource: "shelf" })),
        Err(FollowRefusal::OwnShelf) => Err(ApiError(AppError::Validation {
            message: "this shelf is already yours".to_owned(),
            field_errors: BTreeMap::new(),
        })),
        Err(FollowRefusal::NotPublic) => Err(ApiError(AppError::Validation {
            message: "this shelf is not published, so it cannot be followed".to_owned(),
            field_errors: BTreeMap::new(),
        })),
    }
}

/// Whether this reader follows this shelf — the question a shelf page asks to choose between "Follow" and "Following".
///
/// `false` covers both "not followed" and "no such shelf", and that is deliberate: a followed shelf is one whose follow door
/// already refused the caller for being their own or unpublished, so a follow state reveals nothing those refusals did not.
async fn is_following(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let following =
        darkhold_db::shelf_follows::follows(state.db(), &user.account_id.to_string(), &id).await?;
    Ok(Json(serde_json::json!({ "following": following })))
}

/// Stop following a shelf. Idempotent the other way too: unfollowing what you do not follow is `204`, not an error, because the
/// client's intent ("I do not follow this") is already true.
async fn unfollow_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    darkhold_db::shelf_follows::unfollow(state.db(), &user.account_id.to_string(), &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// One shelf, with the items on it.
async fn get_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let account = user.account_id.to_string();
    let shelf = library::find_shelf(state.db(), &account, &id)
        .await?
        .ok_or_else(|| ApiError(AppError::NotFound { resource: "shelf" }))?;
    let item_ids = library::shelf_item_ids(state.db(), &account, &shelf.id).await?;
    let count = i64::try_from(item_ids.len()).unwrap_or(i64::MAX);
    Ok(Json(serde_json::json!({
        "shelf": shelf_json(&shelf, Some(count)),
        "library_item_ids": item_ids,
    })))
}

/// A partial shelf update.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ShelfPatchBody {
    name: Option<String>,
    description: Option<String>,
    is_public: Option<bool>,
    position: Option<i64>,
    expected_version: i64,
}

/// Rename, describe, share or reorder a shelf.
///
/// The version is required and a mismatch is a `409`, not a silent overwrite:
/// two tabs renaming the same shelf is the ordinary case, and the second one
/// should be told rather than obeyed.
async fn patch_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
    Json(body): Json<ShelfPatchBody>,
) -> ApiResult<StatusCode> {
    let account = user.account_id.to_string();
    let existing = library::find_shelf(state.db(), &account, &id)
        .await?
        .ok_or_else(|| ApiError(AppError::NotFound { resource: "shelf" }))?;
    let name = match body.name.as_deref() {
        Some(raw) => Some(read_shelf_name(raw)?),
        None => None,
    };
    let patch = library::ShelfPatch {
        name: name.as_deref(),
        description: body.description.as_deref(),
        is_public: body.is_public,
        position: body.position,
    };
    let changed =
        library::update_shelf(state.db(), &account, &id, &patch, body.expected_version).await?;
    if !changed {
        return Err(ApiError(AppError::RevisionConflict {
            expected: body.expected_version,
            actual: existing.version,
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Delete a shelf.
///
/// The items on it stay in the library — spec §14.1: "Deleting a shelf does not
/// delete its works".
async fn delete_shelf_route(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let removed = library::delete_shelf(state.db(), &user.account_id.to_string(), &id).await?;
    if !removed {
        return Err(ApiError(AppError::NotFound { resource: "shelf" }));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Put an item on a shelf.
async fn add_to_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path((id, item_id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let placed =
        library::add_shelf_item(state.db(), &user.account_id.to_string(), &id, &item_id, 0).await?;
    if !placed {
        // The statement joins both ends against the account, so nothing placed
        // means the shelf or the item is not this reader's — which is answered
        // as "no such item" rather than as a permission error, because the
        // existence of somebody else's item is not ours to confirm.
        return Err(ApiError(AppError::NotFound {
            resource: "shelf or library item",
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Take an item off a shelf.
async fn remove_from_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path((id, item_id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let removed =
        library::remove_shelf_item(state.db(), &user.account_id.to_string(), &id, &item_id).await?;
    if !removed {
        return Err(ApiError(AppError::NotFound {
            resource: "shelf placement",
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Bookmarks
// ---------------------------------------------------------------------------

/// A bookmark as it arrives.
///
/// The derived default is the interesting part: every field is absent-and-false
/// or absent-and-empty, and `is_public` is therefore `false` when the body does
/// not say — which is spec §14.1's "default bookmarks to private". The column
/// carries its own default for the same reason, so neither layer is the only
/// one holding that promise.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct BookmarkBody {
    subject_type: String,
    subject_id: String,
    unit_id: Option<String>,
    position_permille: Option<i64>,
    note: String,
    is_public: bool,
}

fn bookmark_json(row: &library::Bookmark) -> serde_json::Value {
    serde_json::json!({
        "id": row.id,
        "subject_type": row.subject_type,
        "subject_id": row.subject_id,
        "unit_id": row.unit_id,
        "position_permille": row.position_permille,
        "note": row.note,
        "is_public": row.is_public,
        "created_at": row.created_at,
        "updated_at": row.updated_at,
        "version": row.version,
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct BookmarksQuery {
    subject_type: Option<String>,
    subject_id: Option<String>,
}

/// The reader's bookmarks.
async fn list_bookmarks(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Query(query): Query<BookmarksQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let rows = library::bookmarks_for(
        state.db(),
        &user.account_id.to_string(),
        query.subject_type.as_deref(),
        query.subject_id.as_deref(),
    )
    .await?;
    // M71-04: a bookmark on a work carries where that work's text lives. A bookmark on a library item does not: the
    // item IS the pointer, and asking which work it points at would answer a different question.
    let mut items: Vec<serde_json::Value> = rows.iter().map(bookmark_json).collect();
    let works: Vec<String> = items
        .iter()
        .filter(|item| item.get("subject_type").and_then(|v| v.as_str()) == Some("work"))
        .filter_map(|item| {
            item.get("subject_id")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
        })
        .collect();
    if !works.is_empty() {
        let provenance = super::provenance::for_work_ids(&state, &works).await;
        for item in items.iter_mut() {
            if item.get("subject_type").and_then(|v| v.as_str()) != Some("work") {
                continue;
            }
            let Some(id) = item
                .get("subject_id")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
            else {
                continue;
            };
            if let (Some(word), Some(object)) = (provenance.get(&id), item.as_object_mut()) {
                object.insert(
                    "provenance".to_owned(),
                    serde_json::Value::String(word.as_str().to_owned()),
                );
            }
        }
    }
    Ok(Json(serde_json::json!({
        "items": items,
        "next_cursor": null,
    })))
}

/// Add a bookmark.
async fn create_bookmark(
    State(state): State<AppState>,
    RequireActorScoped { actor }: RequireActorScoped,
    Json(body): Json<BookmarkBody>,
) -> ApiResult<(StatusCode, Json<serde_json::Value>)> {
    // `library.read`, not a write scope: a bookmark is a fact about the
    // caller's own shelf, and writing one changes nothing the author of the
    // work can observe. It is a read of the library with a local side effect.
    let actor = actor.require(Scope::LibraryRead)?;
    if !darkhold_domain::library::is_known_subject(&body.subject_type) {
        return Err(ApiError(AppError::Validation {
            message: "a bookmark must be attached to a work or a library item".to_owned(),
            field_errors: Default::default(),
        }));
    }
    if let Some(permille) = body.position_permille {
        if !(0..=1000).contains(&permille) {
            return Err(ApiError(AppError::Validation {
                message: "a bookmark position is a thousandth of a unit, so 0 to 1000".to_owned(),
                field_errors: Default::default(),
            }));
        }
    }
    let row = library::create_bookmark(
        state.db(),
        &actor.account_id.to_string(),
        &library::NewBookmark {
            subject_type: &body.subject_type,
            subject_id: &body.subject_id,
            unit_id: body.unit_id.as_deref(),
            position_permille: body.position_permille,
            note: &body.note,
            is_public: body.is_public,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(bookmark_json(&row))))
}

/// One bookmark.
async fn get_bookmark(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let row = library::find_bookmark(state.db(), &user.account_id.to_string(), &id)
        .await?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "bookmark",
            })
        })?;
    Ok(Json(bookmark_json(&row)))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct BookmarkPatchBody {
    note: Option<String>,
    position_permille: Option<i64>,
    is_public: Option<bool>,
    expected_version: i64,
}

/// Change a bookmark's note, position or visibility.
async fn patch_bookmark(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
    Json(body): Json<BookmarkPatchBody>,
) -> ApiResult<StatusCode> {
    let account = user.account_id.to_string();
    let existing = library::find_bookmark(state.db(), &account, &id)
        .await?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "bookmark",
            })
        })?;
    let patch = library::BookmarkPatch {
        note: body.note.as_deref(),
        position_permille: body.position_permille,
        is_public: body.is_public,
    };
    let changed =
        library::update_bookmark(state.db(), &account, &id, &patch, body.expected_version).await?;
    if !changed {
        return Err(ApiError(AppError::RevisionConflict {
            expected: body.expected_version,
            actual: existing.version,
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Delete a bookmark.
async fn delete_bookmark_route(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let removed = library::delete_bookmark(state.db(), &user.account_id.to_string(), &id).await?;
    if !removed {
        return Err(ApiError(AppError::NotFound {
            resource: "bookmark",
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// The library listing
// ---------------------------------------------------------------------------

/// The reader's library, filtered, sorted and paged.
async fn query_library_items(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Query(params): Query<LibraryItemsParams>,
) -> ApiResult<Json<serde_json::Value>> {
    let account = user.account_id.to_string();
    let cursor = params.cursor.as_deref().map(decode_cursor).transpose()?;
    let limit = params.limit.unwrap_or(PAGE);
    let query = LibraryItemsParams {
        shelves: params.shelves.clone(),
        tags: params.tags.clone(),
        statuses: params.statuses.clone(),
        source: params.source.clone(),
        updated_since: params.updated_since.clone(),
        sort: params.sort.clone(),
        cursor: None,
        limit: None,
    }
    .into_query()?;

    let offset = cursor.unwrap_or(0);
    let page = library::query_library(state.db(), &account, &query, limit, offset).await?;

    // What the reader has done with each item, in three queries for the page
    // rather than three per card. The card shows a reading status, the reader's
    // own tags and the shelves a work sits on, and none of that is a property of
    // the work — so it is fetched here rather than joined into the listing's own
    // statement, where it would multiply rows for every tag.
    let ids: Vec<String> = page.items.iter().map(|item| item.id.clone()).collect();
    let facts = library::facts_for_items(state.db(), &account, &ids).await?;
    let returned = i64::try_from(page.items.len()).unwrap_or(i64::MAX);
    let next = offset + returned;
    let next_cursor = if next < page.total {
        Some(encode_cursor(next))
    } else {
        None
    };

    Ok(Json(serde_json::json!({
        "items": page
            .items
            .iter()
            .map(|row| {
                let facts = facts.get(&row.id);
                item_json(
                    &state,
                    row,
                    facts.and_then(|f| f.status).map(|s| s.as_str()),
                    facts.map_or(&[][..], |f| f.shelves.as_slice()),
                    facts.map_or(&[][..], |f| f.tags.as_slice()),
                )
            })
            .collect::<Vec<_>>(),
        "total": page.total,
        "next_cursor": next_cursor,
    })))
}

/// A place in an imported work: the source's chapter/section id, plus a character
/// offset *inside that one unit*.
///
/// Row 264. There is no merged document here, and creating a byte offset into a
/// concatenation of all units would make the address depend on markup the
/// renderer might change. Both halves are mandatory: a missing unit or offset
/// is a 400 from the query extractor, not "start at the beginning".
#[derive(Debug, Deserialize)]
struct ItemBodyAnchor {
    unit: String,
    offset: usize,
}

/// Read stored prose from one imported unit.
///
/// Ownership is checked before the unit is looked up, so another reader gets
/// the same 404 as a nonexistent item and an anonymous caller gets 401 from
/// `RequireSession` before the handler runs. The bytes come from the same
/// `BlobStore` the importer wrote; no second body store and no checksum logic
/// is repeated here.
async fn read_item_body(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
    Query(anchor): Query<ItemBodyAnchor>,
) -> ApiResult<Json<serde_json::Value>> {
    let account = user.account_id.to_string();
    if !library::library_item_exists(state.db(), &account, &id).await? {
        return Err(ApiError(AppError::NotFound {
            resource: "library item",
        }));
    }

    let unit = imports::latest_units_for_item(state.db(), &id)
        .await?
        .into_iter()
        .find(|unit| unit.source_unit_key == anchor.unit && unit.state == "stored")
        .ok_or_else(|| {
            ApiError(AppError::Validation {
                message: "that chapter/section anchor is not a stored unit of this library item"
                    .to_owned(),
                field_errors: BTreeMap::from([(
                    "unit".to_owned(),
                    "no stored unit with that id".to_owned(),
                )]),
            })
        })?;
    let Some(checksum) = unit.content_blob_checksum.as_deref() else {
        return Err(ApiError(AppError::NotFound {
            resource: "library item body",
        }));
    };
    let store = BlobStore::new(state.config().storage.root.clone());
    let Some(bytes) = store.get(state.db(), checksum).await? else {
        return Err(ApiError(AppError::NotFound {
            resource: "library item body",
        }));
    };
    let body = String::from_utf8_lossy(&bytes);
    let length = body.chars().count();
    if anchor.offset > length {
        return Err(ApiError(AppError::Validation {
            message: format!(
                "offset {} is past the end of the anchored unit ({} characters)",
                anchor.offset, length
            ),
            field_errors: BTreeMap::from([(
                "offset".to_owned(),
                format!("must be at most {length}"),
            )]),
        }));
    }
    let slice: String = body.chars().skip(anchor.offset).collect();

    Ok(Json(json!({
        "item_id": id,
        "unit": unit.source_unit_key,
        "ordinal": unit.ordinal,
        "title": unit.title,
        "offset": anchor.offset,
        "length": length,
        "body": slice,
    })))
}

/// One library item as the interface consumes it.
///
/// The same projection `/imports` and the M6 library listing used, so a client
/// that already renders an item keeps working: this route replaced that one
/// rather than sitting beside it. The trailing three are the reader's own
/// relationship with the item, which the card draws in every density.
fn item_json(
    state: &AppState,
    row: &imports::LibraryItem,
    reading_status: Option<&str>,
    shelves: &[String],
    tags: &[String],
) -> serde_json::Value {
    let source_display_name = state
        .registry()
        .by_key(&darkhold_scrapers::SourceKey::new(
            darkhold_scrapers::sources::adapter_key_for(&row.source_key).to_owned(),
        ))
        .map_or_else(
            |_| row.source_key.clone(),
            |adapter| adapter.display_name().to_owned(),
        );
    serde_json::json!({
        "id": row.id,
        "source_key": row.source_key,
        "source_work_key": row.source_work_key,
        "source_url": row.source_url,
        "title": row.title,
        "author_text": row.author_text,
        "author_url": row.author_url,
        "summary": row.summary,
        "language": row.language,
        "word_count": row.word_count,
        "unit_count": row.unit_count,
        "source_display_name": source_display_name,
        "status": row.status,
        "source_updated_at": row.source_updated_at,
        "last_synced_at": row.last_synced_at,
        "created_at": row.created_at,
        "updated_at": row.updated_at,
        "reading_status": reading_status,
        "shelves": shelves,
        "tags": tags,
    })
}

// ---------------------------------------------------------------------------
// Private tags
// ---------------------------------------------------------------------------

/// The reader's own tags on one item.
async fn list_item_tags(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let tags = library::tags_for(
        state.db(),
        &user.account_id.to_string(),
        SUBJECT_LIBRARY_ITEM,
        &id,
    )
    .await?;
    Ok(Json(serde_json::json!({
        "items": tags,
        "next_cursor": null,
    })))
}

/// Tag one item.
async fn add_item_tag(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path((id, tag)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let tag = normalise_tag(&tag).ok_or_else(|| {
        ApiError(AppError::Validation {
            message: "a tag must be between one and sixty-four characters".to_owned(),
            field_errors: Default::default(),
        })
    })?;
    // Same subject check as the status door: a tag on a subject that is not
    // the reader's item is a write into nobody's namespace, and the row it
    // leaves behind survives the item being removed.
    if !library::library_item_exists(state.db(), &user.account_id.to_string(), &id).await? {
        return Err(ApiError(AppError::NotFound {
            resource: "library item",
        }));
    }
    library::add_private_tag(
        state.db(),
        &user.account_id.to_string(),
        SUBJECT_LIBRARY_ITEM,
        &id,
        &tag,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Untag one item.
async fn remove_item_tag(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path((id, tag)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let Some(tag) = normalise_tag(&tag) else {
        // A tag that cannot exist cannot be attached, so its absence is the
        // honest answer rather than a validation failure.
        return Ok(StatusCode::NO_CONTENT);
    };
    let removed = library::remove_private_tag(
        state.db(),
        &user.account_id.to_string(),
        SUBJECT_LIBRARY_ITEM,
        &id,
        &tag,
    )
    .await?;
    if !removed {
        return Err(ApiError(AppError::NotFound {
            resource: "tag on this item",
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Reading status
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct StatusBody {
    status: String,
}

/// The reader's status for one item.
///
/// The listing carries the status for every item on the page, so this is not how
/// a list draws its markers: it is for a screen that shows one item and has not
/// loaded a page to find out.
async fn read_status(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let row = library::reading_status_for(
        state.db(),
        &user.account_id.to_string(),
        SUBJECT_LIBRARY_ITEM,
        &id,
    )
    .await?;
    match row {
        Some(row) => Ok(Json(status_json(&row))),
        None => Err(ApiError(AppError::NotFound {
            resource: "reading status",
        })),
    }
}

/// Set the reader's status for an item.
async fn set_status(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
    Json(body): Json<StatusBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let Some(status) = ReadingStatus::parse(&body.status) else {
        return Err(ApiError(AppError::Validation {
            message: format!("`{}` is not a reading status this build knows", body.status),
            field_errors: Default::default(),
        }));
    };
    // The subject has to be a thing the reader actually has. Without this the
    // door accepts any UUID in the instance, writes a `reading_status` row
    // against a subject that does not exist, and answers 200 -- and the
    // reader's own dashboard then shows a zero that nothing on the page can
    // explain. A status with no subject is a client bug, not a stored fact.
    if !library::library_item_exists(state.db(), &user.account_id.to_string(), &id).await? {
        return Err(ApiError(AppError::NotFound {
            resource: "library item",
        }));
    }
    let row = library::set_reading_status(
        state.db(),
        &user.account_id.to_string(),
        SUBJECT_LIBRARY_ITEM,
        &id,
        status,
    )
    .await?;
    Ok(Json(status_json(&row)))
}

/// Clear the reader's status for an item.
async fn clear_status(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let removed = library::clear_reading_status(
        state.db(),
        &user.account_id.to_string(),
        SUBJECT_LIBRARY_ITEM,
        &id,
    )
    .await?;
    if !removed {
        return Err(ApiError(AppError::NotFound {
            resource: "reading status",
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Saved views
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct ViewBody {
    name: String,
    /// A library query, when one was sent at all.
    ///
    /// `Option` rather than a defaulted value so "the caller sent no query" and
    /// "the caller sent an empty one" are different answers — the kind checks
    /// below need the first, and a defaulted field cannot tell them apart.
    #[serde(default)]
    query: Option<LibraryQuery>,
    /// `library` (the default) or `catalogue`; a catalogue view carries `params`.
    #[serde(default)]
    kind: Option<String>,
    /// A catalogue query, as the canonical query string the caller sends to
    /// `/catalogue` — stored verbatim (M63-06).
    #[serde(default)]
    params: Option<String>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    sort: Option<String>,
}

fn view_json(row: &library::SavedView) -> serde_json::Value {
    serde_json::json!({
        "id": row.id,
        "name": row.name,
        "kind": row.kind.as_str(),
        "query": row.query,
        "params": row.params,
        "needs_repair": row.needs_repair,
        "query_version": row.query_version,
        "sort": row.sort.as_str(),
        "scope": row.scope.as_str(),
        "pinned": row.pinned,
        "is_public": row.is_public,
        "created_at": row.created_at,
        "updated_at": row.updated_at,
        "version": row.version,
    })
}

/// The reader's saved views.
async fn list_views(
    State(state): State<AppState>,
    RequireActorScoped { actor }: RequireActorScoped,
) -> ApiResult<Json<serde_json::Value>> {
    // `library.read`: a session passes (its authority was settled at login), a token must carry
    // it. This is the verb a timer runs, so it is the one that has to accept a token; the verbs
    // that create, rename and delete stay session-only on purpose — see `create_view`.
    let actor = actor.require(Scope::LibraryRead)?;
    let rows = library::saved_views_for(state.db(), &actor.account_id.to_string()).await?;
    Ok(Json(serde_json::json!({
        "items": rows.iter().map(view_json).collect::<Vec<_>>(),
        "next_cursor": null,
    })))
}

/// Store a query as a view.
///
/// A public view that filters by a shelf, a private tag or a reading status is
/// refused by the domain, not by this handler — see
/// [`darkhold_db::library::create_saved_view`], which validates before it
/// writes so no second caller can forget to.
async fn create_view(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Json(body): Json<ViewBody>,
) -> ApiResult<(StatusCode, Json<serde_json::Value>)> {
    let scope = body
        .scope
        .as_deref()
        .map_or_else(ViewScope::default, |raw| {
            ViewScope::parse(raw).unwrap_or_default()
        });
    let kind = match body.kind.as_deref() {
        None => {
            if body.params.is_some() {
                library::SavedViewKind::Catalogue
            } else {
                library::SavedViewKind::Library
            }
        }
        Some(raw) => library::SavedViewKind::parse(raw).ok_or_else(|| {
            ApiError(AppError::Validation {
                message: format!(
                    "kind: \"{raw}\" is not a view kind this build stores — `library` or `catalogue`"
                ),
                field_errors: Default::default(),
            })
        })?,
    };
    let account_id = user.account_id.to_string();
    let row = match kind {
        library::SavedViewKind::Catalogue => {
            if body.query.is_some() {
                return Err(ApiError(AppError::Validation {
                    message:
                        "query: a catalogue view carries `params`, not a library `query` — send \
                              one or the other"
                            .to_owned(),
                    field_errors: Default::default(),
                }));
            }
            let params = body.params.as_deref().ok_or_else(|| {
                ApiError(AppError::Validation {
                    message: "params: a catalogue view needs the query string it stands for"
                        .to_owned(),
                    field_errors: Default::default(),
                })
            })?;
            library::create_catalogue_view(
                state.db(),
                &account_id,
                &body.name,
                params,
                scope,
                body.pinned,
            )
            .await
        }
        library::SavedViewKind::Library => {
            if body.params.is_some() {
                return Err(ApiError(AppError::Validation {
                    message:
                        "params: a library view carries `query`, not catalogue `params` — send \
                              one or the other"
                            .to_owned(),
                    field_errors: Default::default(),
                }));
            }
            let query = body.query.unwrap_or_default();
            let sort = body.sort.as_deref().map_or(query.sort, LibrarySort::parse);
            library::create_saved_view(
                state.db(),
                &account_id,
                &body.name,
                &query,
                scope,
                body.pinned,
                sort,
            )
            .await
        }
    }
    .map_err(|error| {
        ApiError(AppError::Validation {
            message: error.to_string(),
            field_errors: Default::default(),
        })
    })?;
    Ok((StatusCode::CREATED, Json(view_json(&row))))
}

#[derive(Debug, Deserialize)]
struct RunBody {
    /// The ids the caller just saw, in the order its page returned them.
    ids: Vec<String>,
}

/// Record a run of a saved query and answer what is new since the last one.
///
/// The client sends the ids it saw and does not have to keep any state of its
/// own: the diff belongs to the query, so a second machine running the same name
/// gets the same answer (M63-06).
async fn record_view_run(
    State(state): State<AppState>,
    RequireActorScoped { actor }: RequireActorScoped,
    Path(id): Path<String>,
    Json(body): Json<RunBody>,
) -> ApiResult<Json<serde_json::Value>> {
    // A run row is bookkeeping for a read, not a change to what the account can see, so a token
    // holding only `library.read` may write it — otherwise every scheduled `--digest-diff` would
    // need a write scope it has no other use for.
    let actor = actor.require(Scope::LibraryRead)?;
    let run = library::record_run(state.db(), &actor.account_id.to_string(), &id, &body.ids)
        .await?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "saved view",
            })
        })?;
    Ok(Json(serde_json::json!({
        "new_ids": run.new_ids,
        "previous": run.previous,
        "ran_at": run.ran_at,
    })))
}

/// Run every saved view the caller owns and ring the bell for what is new.
///
/// `library.read` is enough for the same reason `POST /saved-views/:id/runs` accepts it: a sweep is bookkeeping
/// over a read the account is already allowed to perform, and requiring a write scope would make the scheduled
/// path need a credential it has no other use for.
async fn run_alerts(
    State(state): State<AppState>,
    RequireActorScoped { actor }: RequireActorScoped,
) -> ApiResult<Json<serde_json::Value>> {
    let actor = actor.require(Scope::LibraryRead)?;
    let report = crate::alerts::sweep_account(&state, &actor.account_id.to_string()).await?;
    Ok(Json(serde_json::json!(report)))
}

/// One view.
async fn get_view(
    State(state): State<AppState>,
    RequireActorScoped { actor }: RequireActorScoped,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let actor = actor.require(Scope::LibraryRead)?;
    let row = library::find_saved_view(state.db(), &actor.account_id.to_string(), &id)
        .await?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "saved view",
            })
        })?;
    Ok(Json(view_json(&row)))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ViewPatchBody {
    name: Option<String>,
    pinned: Option<bool>,
    expected_version: i64,
}

/// Rename or pin a view.
async fn patch_view(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
    Json(body): Json<ViewPatchBody>,
) -> ApiResult<StatusCode> {
    let account = user.account_id.to_string();
    let existing = library::find_saved_view(state.db(), &account, &id)
        .await?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "saved view",
            })
        })?;
    let changed = library::update_saved_view(
        state.db(),
        &account,
        &id,
        body.name.as_deref(),
        body.pinned,
        body.expected_version,
    )
    .await?;
    if !changed {
        return Err(ApiError(AppError::RevisionConflict {
            expected: body.expected_version,
            actual: existing.version,
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Name a saved view (M69-21), or clear its name with `{"slug": null}`.
async fn set_saved_view_slug(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> ApiResult<StatusCode> {
    // `null` clears the name; a missing key is a client bug and says so, because a PATCH that silently means "clear" would let a
    // typo unpublish a reader's address.
    let Some(value) = body.get("slug") else {
        return Err(ApiError(AppError::Validation {
            message: "send `slug` as a string, or null to clear it".to_owned(),
            field_errors: BTreeMap::new(),
        }));
    };
    let slug = match value {
        serde_json::Value::Null => None,
        serde_json::Value::String(text) if darkhold_db::library::valid_slug(text) => {
            Some(text.as_str())
        }
        serde_json::Value::String(text) => {
            return Err(ApiError(AppError::Validation {
                message: format!(
                    "`{text}` is not a usable name: lowercase letters, digits and single hyphens, up to 64 characters"
                ),
                field_errors: BTreeMap::new(),
            }))
        }
        _ => {
            return Err(ApiError(AppError::Validation {
                message: "`slug` must be a string or null".to_owned(),
                field_errors: BTreeMap::new(),
            }))
        }
    };
    let changed = darkhold_db::library::set_saved_view_slug(
        state.db(),
        &user.account_id.to_string(),
        &id,
        slug,
    )
    .await
    .map_err(|error| {
        ApiError(AppError::Validation {
            message: error.to_string(),
            field_errors: BTreeMap::new(),
        })
    })?;
    if !changed {
        return Err(ApiError(AppError::NotFound {
            resource: "saved view",
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// One saved view by the name its reader gave it.
async fn get_saved_view_by_slug(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(slug): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let account = user.account_id.to_string();
    let id = darkhold_db::library::saved_view_id_for_slug(state.db(), &account, &slug)
        .await?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "saved view",
            })
        })?;
    let row = darkhold_db::library::find_saved_view(state.db(), &account, &id)
        .await?
        .ok_or_else(|| {
            ApiError(AppError::NotFound {
                resource: "saved view",
            })
        })?;
    Ok(Json(view_json(&row)))
}

/// Delete a view.
async fn delete_view_route(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    let removed = library::delete_saved_view(state.db(), &user.account_id.to_string(), &id).await?;
    if !removed {
        return Err(ApiError(AppError::NotFound {
            resource: "saved view",
        }));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Update checks and storage
// ---------------------------------------------------------------------------

/// Queue a check of the reader's library against its sources.
async fn start_update_check(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<(StatusCode, Json<serde_json::Value>)> {
    let account = user.account_id.to_string();
    let item_count: i64 = library::storage_usage(state.db(), &account)
        .await
        .map(|usage| usage.item_count)?;
    if item_count == 0 {
        // Nothing to check. A job that reads no network and writes no record is
        // a job that looks like it did something.
        return Err(ApiError(AppError::Validation {
            message: "there is nothing in this library to check".to_owned(),
            field_errors: Default::default(),
        }));
    }
    let job_id = jobs::enqueue(
        state.db(),
        darkhold_domain::jobs::JobKind::UpdateCheck,
        &serde_json::json!({ "account_id": account }).to_string(),
        None,
        Some(user.account_id),
        0,
        &darkhold_domain::jobs::RetryPolicy::default(),
    )
    .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "job_id": job_id.to_string(),
            "items": item_count,
        })),
    ))
}

/// What the reader's library occupies.
async fn storage_usage(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<Json<serde_json::Value>> {
    let usage = library::storage_usage(state.db(), &user.account_id.to_string()).await?;
    Ok(Json(serde_json::json!({
        "imported_bytes": usage.imported_bytes,
        "export_bytes": usage.export_bytes,
        "total_bytes": usage.total_bytes,
        "item_count": usage.item_count,
        "blob_count": usage.blob_count,
        // Said in the response as well as in the code, because the number is
        // physical: two items sharing one stored copy count once.
        "counts": "stored bytes, each blob counted once",
    })))
}

// ---------------------------------------------------------------------------
// Batch removal
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct BatchBody {
    ids: Vec<String>,
    /// Whether to delete the imported copies as well as the references.
    #[serde(default)]
    delete_copy: bool,
}

/// Remove several library items at once.
///
/// Answers with the per-item outcome spec §14.3 fixes, and with the sentence an
/// interface should show. The storage a `delete_copy` request frees is reported
/// as bytes, which is the number the reader was shown before they confirmed.
async fn batch_remove_items(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Json(body): Json<BatchBody>,
) -> ApiResult<Json<serde_json::Value>> {
    if body.ids.is_empty() {
        return Err(ApiError(AppError::Validation {
            message: "a batch needs at least one item".to_owned(),
            field_errors: Default::default(),
        }));
    }
    if body.ids.len() > 200 {
        return Err(ApiError(AppError::Validation {
            message: "a batch is limited to two hundred items".to_owned(),
            field_errors: Default::default(),
        }));
    }

    let account = user.account_id.to_string();
    let outcome =
        library::remove_library_items(state.db(), &account, &body.ids, body.delete_copy).await?;

    // Whatever the removal orphaned, and no more: the store checks the
    // reference count again before it deletes anything, and a blob that turned
    // out to be shared is left alone.
    let mut freed_bytes: i64 = 0;
    if !outcome.orphaned_checksums.is_empty() {
        // Sized before the deletion, because the deletion takes the row that
        // carries the size.
        let sizes = library::blob_sizes(state.db(), &outcome.orphaned_checksums).await?;
        let size_of = |checksum: &str| {
            sizes
                .iter()
                .find(|(known, _)| known == checksum)
                .map_or(0, |(_, bytes)| *bytes)
        };
        let store = BlobStore::new(state.config().storage.root.clone());
        for checksum in &outcome.orphaned_checksums {
            match store.delete_if_unreferenced(state.db(), checksum).await {
                // Only bytes that really went are reported as freed, so the
                // number the reader is shown after the fact is not larger than
                // what the disk gave back.
                Ok(true) => freed_bytes += size_of(checksum),
                Ok(false) => {}
                Err(error) => {
                    // A file that could not be removed does not un-remove the
                    // item: the reference is already gone and the next
                    // collection pass picks the blob up.
                    tracing::warn!(%checksum, %error, "could not free an orphaned blob");
                }
            }
        }
    }

    let removed = outcome.outcome.succeeded.len();
    Ok(Json(serde_json::json!({
        "succeeded": outcome.outcome.succeeded,
        "failed": outcome.outcome.failed,
        "summary": BatchOutcome::from_parts(outcome.outcome.succeeded.clone(), outcome.outcome.failed.clone())
            .summary("removed", "removed"),
        "freed_bytes": freed_bytes,
        "delete_copy": body.delete_copy,
        "removed": removed,
    })))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Validate a shelf name, returning it trimmed.
///
/// Refused rather than truncated: a shelf whose name the reader cannot see in
/// full is a shelf they cannot tell from another one.
fn read_shelf_name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ApiError(AppError::Validation {
            message: "a shelf needs a name".to_owned(),
            field_errors: Default::default(),
        }));
    }
    if name.chars().count() > MAX_SHELF_NAME_CHARS {
        return Err(ApiError(AppError::Validation {
            message: format!("a shelf name is at most {MAX_SHELF_NAME_CHARS} characters"),
            field_errors: Default::default(),
        }));
    }
    Ok(name.to_owned())
}

/// `GET /shelf-documents[?format=json]` — every saved view and the query that makes it (M45-72).
///
/// Markdown by default: this is a document meant to be read, posted and committed, so the content type says
/// so and the bytes do not depend on a client. `format=json` returns the same object for a client that would
/// rather render it itself.
///
/// A view whose stored document this build cannot read is printed as unreadable rather than as a shelf with
/// no filters — "I cannot read this" and "this has no filters" are different claims, and only the first is
/// true.
async fn shelf_documents(
    State(state): State<AppState>,
    RequireActorScoped { actor }: RequireActorScoped,
    headers: axum::http::HeaderMap,
    Query(params): Query<ShelfDocumentParams>,
) -> ApiResult<axum::response::Response> {
    // `library.read`: the same verb `list_views` uses, so a timer can publish the page with a token.
    let actor = actor.require(Scope::LibraryRead)?;
    let rows =
        darkhold_db::shelf_document::shelves_for_account(state.db(), &actor.account_id.to_string())
            .await?;
    let shelves: Vec<darkhold_domain::shelf_document::Shelf> = rows
        .into_iter()
        .map(|row| {
            let query_text = darkhold_domain::shelf_document::query_text(&row.document)
                .unwrap_or_else(|| {
                    "(this instance cannot read the query this view stores)".to_owned()
                });
            darkhold_domain::shelf_document::Shelf {
                name: row.name,
                scope: row.scope,
                pinned: row.pinned,
                query_text,
                last_changed: row.last_changed,
                last_run: row
                    .last_run
                    .map(|(ran_at, seen)| darkhold_domain::shelf_document::Run { ran_at, seen }),
            }
        })
        .collect();

    if params
        .format
        .as_deref()
        .is_some_and(|f| f.eq_ignore_ascii_case("json"))
    {
        return Ok(Json(serde_json::json!({ "items": shelves })).into_response());
    }
    let instance = headers
        .get(axum::http::header::HOST)
        .and_then(|value| value.to_str().ok())
        .filter(|host| !host.is_empty())
        .unwrap_or("this instance");
    let document = darkhold_domain::shelf_document::render(instance, &shelves);
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            "text/markdown; charset=utf-8",
        )],
        document,
    )
        .into_response())
}

/// The page's own query string: one optional format.
#[derive(Debug, serde::Deserialize)]
struct ShelfDocumentParams {
    format: Option<String>,
}

// ---------------------------------------------------------------------------
// M70-13: the four reads the library store already had
// ---------------------------------------------------------------------------

/// How many items sit in each reading status, for the reader's own dashboard.
///
/// Every status is reported, including the ones at zero: a chart that hides "0 finished" makes the reader wonder
/// whether the number is missing or whether they have finished nothing, and the second answer is useful.
async fn reading_status_counts(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<Json<Value>> {
    let rows = library::reading_status_counts(state.db(), &user.account_id.to_string()).await?;
    let mut counts = serde_json::Map::new();
    for status in [
        ReadingStatus::WantToRead,
        ReadingStatus::Reading,
        ReadingStatus::OnHold,
        ReadingStatus::Dropped,
        ReadingStatus::Finished,
    ] {
        counts.insert(status.as_str().to_string(), json!(0));
    }
    let mut total = 0i64;
    for (status, count) in rows {
        counts.insert(status.as_str().to_string(), json!(count));
        total += count;
    }
    Ok(Json(json!({ "counts": counts, "total": total })))
}

/// The reader's private tags and how often each is used.
///
/// Private tags are the reader's own vocabulary for their library, so this is the read behind a tag cloud, and the
/// counts are the reader's own — no other account contributes to them.
async fn tags_for_account(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<Json<Value>> {
    let rows = library::tags_for_account(state.db(), &user.account_id.to_string()).await?;
    let tags: Vec<Value> = rows
        .into_iter()
        .map(|(tag, count)| json!({ "tag": tag, "count": count }))
        .collect();
    Ok(Json(json!({ "tags": tags })))
}

async fn bookmark_count(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
) -> ApiResult<Json<Value>> {
    let count = library::bookmark_count(state.db(), &user.account_id.to_string()).await?;
    Ok(Json(json!({ "count": count })))
}

/// Which of the reader's shelves hold one item.
///
/// The reason this is not already in the item view: an item can be in several shelves and the answer is a set, not a
/// boolean — "is it shelved" loses the shelf names, and those are what the reader named the collection for.
async fn item_shelves(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let shelves = library::shelves_holding(state.db(), &user.account_id.to_string(), &id).await?;
    Ok(Json(json!({ "library_item_id": id, "shelves": shelves })))
}

/// Differences an update check found, at or after `since` (RFC 3339), newest first.
///
/// `since` is required rather than defaulted: "everything ever found" is a different question with an unbounded answer,
/// and a poll loop that forgot the parameter would read the whole history every time.
async fn update_checks_since(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Query(query): Query<UpdateChecksQuery>,
) -> ApiResult<Json<Value>> {
    let since = query.since.trim();
    if since.is_empty() {
        let mut field_errors = std::collections::BTreeMap::new();
        field_errors.insert("since".to_string(), "an RFC 3339 timestamp".to_string());
        return Err(ApiError(AppError::Validation {
            message: "`since` is required".to_string(),
            field_errors,
        }));
    }
    let rows =
        library::update_checks_since(state.db(), &user.account_id.to_string(), since).await?;
    let checks: Vec<Value> = rows
        .into_iter()
        .map(|check| {
            json!({
                "id": check.id,
                "library_item_id": check.library_item_id,
                "checked_at": check.checked_at,
                "found_changes": check.found_changes,
                // The stored report, parsed when it is JSON and passed through as text when it is not — a corrupt
                // report should be visible as corrupt rather than silently becoming `null`.
                "report": serde_json::from_str::<Value>(&check.report_json)
                    .unwrap_or_else(|_| Value::String(check.report_json.clone())),
            })
        })
        .collect();
    Ok(Json(json!({ "checks": checks })))
}

#[derive(Debug, Deserialize)]
struct UpdateChecksQuery {
    #[serde(default)]
    since: String,
}

/// The latest change check for one item.
///
/// `update_checks_since` answers "everything that moved since T" for a poll loop; this answers "what did the last check
/// of *this* item find", which is the question an item's own page asks. Both read the same table, and the answer for an
/// item nobody has checked is `null` rather than an empty object: "we have never looked" and "we looked and found
/// nothing" are different facts, and only one of them is worth telling a reader.
async fn item_latest_update(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let account = user.account_id.to_string();
    let check = library::latest_update_check(state.db(), &account, &id).await?;
    let body = match check {
        Some(check) => json!({
            "id": check.id,
            "library_item_id": check.library_item_id,
            "checked_at": check.checked_at,
            "found_changes": check.found_changes,
            // Parsed when JSON, passed through as text when not — see `update_checks_since`.
            "report": serde_json::from_str::<Value>(&check.report_json)
                .unwrap_or_else(|_| Value::String(check.report_json.clone())),
        }),
        None => Value::Null,
    };
    Ok(Json(json!({ "library_item_id": id, "last_check": body })))
}

/// The bookmarks other readers have made public on one subject.
///
/// The store function is the only query in its module that takes no `account_id`, because it exists to serve readers
/// rather than its caller. What this door must not do is hand back the row as stored: a `Bookmark` carries the owner's
/// **account id** and their **private note**, and a bookmark being public does not publish either. So the projection is
/// the fact of the bookmark — when, where in the unit — and a count, never a reader identity. The id is omitted too:
/// nothing public needs it, and a stable row id is a capability nobody granted.
async fn public_bookmarks(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let rows = library::public_bookmarks_for(state.db(), "work", &id).await?;
    let count = rows.len();
    let bookmarks: Vec<Value> = rows
        .into_iter()
        .map(|bookmark| {
            json!({
                "unit_id": bookmark.unit_id,
                "position_permille": bookmark.position_permille,
                "created_at": bookmark.created_at,
            })
        })
        .collect();
    Ok(Json(json!({
        "subject_type": "work",
        "subject_id": id,
        "count": count,
        "bookmarks": bookmarks,
    })))
}

/// The window a series shelf asks about, in unix seconds.
///
/// `since`/`until` are unix seconds rather than dates because that is `hit_rate`'s convention, and one caller passing one kind of
/// window everywhere is worth more than a prettier query string.
#[derive(Debug, Deserialize)]
pub struct ShelfWindow {
    since: Option<i64>,
    until: Option<i64>,
}

/// How far back a series shelf looks when the caller does not say: one year.
///
/// A series a reader finished three years ago is not a continuation, and a feed that keeps offering it never moves on. The window
/// is a default and not a rule — `?since=0` asks for all time, which is the answer for somebody who really did pause for years.
const SERIES_SHELF_LOOKBACK_SECONDS: i64 = 365 * 86_400;

/// What to read next in every series the caller is in the middle of.
async fn next_in_series_shelf(
    State(state): State<AppState>,
    RequireSession(user): RequireSession,
    Query(window): Query<ShelfWindow>,
) -> ApiResult<Json<Value>> {
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let until = window.until.unwrap_or(now);
    let since = window
        .since
        .unwrap_or(until - SERIES_SHELF_LOOKBACK_SECONDS);
    // An inverted window is a mistake the caller can see and fix, and answering it with an empty shelf would read as "nothing to
    // read" — a wrong statement about their library. 422 names the field, the same way every other malformed field is answered.
    if since > until {
        return Err(ApiError(AppError::Validation {
            message: "`since` must not be later than `until`".to_owned(),
            field_errors: std::iter::once((
                "since".to_owned(),
                "must not be later than `until`".to_owned(),
            ))
            .collect(),
        }));
    }
    let entries = darkhold_db::series_recs::next_entries(
        state.db(),
        &user.account_id.to_string(),
        since,
        until,
    )
    .await
    .map_err(ApiError::from)?;
    let items: Vec<Value> = entries
        .into_iter()
        .map(|entry| {
            json!({
                // `collection_id` is the store's word for the row; the reader's word for it is a series, and the route speaks the
                // reader's vocabulary (M72's noun list) rather than leaking a table name into a public body.
                "series_id": entry.collection_id,
                "series_title": entry.series_title,
                "work_id": entry.work_id,
                "entry_title": entry.entry_title,
                "position": entry.position,
                "after_work_id": entry.after_work_id,
                "after_position": entry.after_position,
                "origin": entry.origin,
            })
        })
        .collect();
    Ok(Json(json!({
        "window": { "since": since, "until": until },
        "items": items,
    })))
}
