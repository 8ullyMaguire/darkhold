//! Search routes: site search, in-work search, taxonomy autocomplete.
//!
//! Spec §15.4, §15.9.

use crate::auth::{MaybeSession, RequireSession};
use crate::http::{ApiError, ApiResult};
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use darkhold_db::search::{
    search_in_work, search_works_ast_scoped, InWorkMatch, SearchError, SearchFilters,
};
use darkhold_db::search_history as db_history;
use darkhold_db::settings as db_settings;
use darkhold_domain::ids::WorkId;
use darkhold_domain::AppError;
use serde::Deserialize;

/// A private instance answers search only to its operator. The catalogue is
/// closed while the operator is importing; an anonymous search that returned
/// rows would make `instance.mode = "private"` a label rather than a gate.
///
/// `[search] anonymous = true` is the operator's explicit decision to open
/// search on a private instance. The gate then passes — and the rating ceiling
/// the handler applies to a session-less caller (`anonymous_max_rating`) is
/// what keeps the opening from leaking works the instance declares anonymous
/// readers may not see.
fn private_search_denied(
    state: &AppState,
    session: Option<&crate::auth::SessionUser>,
) -> Option<ApiError> {
    if state.config().instance.mode != crate::config::InstanceMode::Private {
        return None;
    }
    if state.config().search.anonymous {
        return None;
    }
    match session {
        Some(user) if crate::routes::admin_scope::holds_estate_claim(state, user) => None,
        _ => Some(ApiError(AppError::AccessDenied)),
    }
}

/// The rating names the search grammar uses; `ast_search::rating_rank` ranks
/// the same four and the two must agree.
pub(crate) fn rating_label(rating: darkhold_domain::policy::ContentRating) -> &'static str {
    use darkhold_domain::policy::ContentRating;
    match rating {
        ContentRating::General => "general",
        ContentRating::Teen => "teen",
        ContentRating::Mature => "mature",
        ContentRating::Explicit => "explicit",
    }
}

/// The stricter of two rating ceilings. `ast_search::rating_rank` ranks the
/// same names; anything it would rank at or above `explicit` loses to a named
/// ceiling here, so the arithmetic that decides what a caller sees never
/// widens the result set by accident.
pub(crate) fn lower_rating(a: &str, b: &str) -> String {
    let rank = |name: &str| match name.trim().to_ascii_lowercase().as_str() {
        "general" => 0,
        "teen" => 1,
        "mature" => 2,
        _ => 3,
    };
    if rank(a) <= rank(b) {
        a.to_owned()
    } else {
        b.to_owned()
    }
}

/// The rating ceiling an anonymous caller is held to on this instance.
///
/// On a private instance the policy declares `anonymous_max_rating`; a caller's
/// own `max_rating` (JSON door) or `rating` (document page) can only lower it.
/// Both paths call this, so the two cannot drift: the document page used to
/// build its `max_rating` from the query parameter alone, which let an
/// anonymous reader ask for `rating=explicit` on an instance that caps
/// anonymous search at Teen.
pub(crate) fn anonymous_rating_ceiling(state: &AppState, requested: Option<&str>) -> Option<String> {
    let declared = if state.config().instance.mode == crate::config::InstanceMode::Private {
        Some(
            rating_label(state.config().instance.mode.access_policy().anonymous_max_rating).to_owned(),
        )
    } else {
        None
    };
    let requested = requested
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    match (requested, declared) {
        (Some(explicit), Some(declared)) => Some(lower_rating(&explicit, &declared)),
        (explicit, declared) => explicit.or(declared),
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/search", get(search))
        // §9.6 / M47-08b. Declared before `/search/in-work/{id}` for readability; axum matches
        // `/search/history` exactly, so the `{id}` route below cannot swallow it.
        .route("/search/history", get(list_history).delete(clear_history))
        .route("/search/in-work/{id}", get(in_work))
        .route("/users/search", get(users_search))
        // The estate index (polaris-search) reached through this product, so the service stays on loopback and
        // the browser never learns its address. `/search` above is this catalogue; this is everything else.
        // Named at the registration site: the route inventory records the name written here, and
        // `get(crate::estate_search::search)` records the word `crate` — a table row that says nothing.
        .route("/estate/search", get(search_estate))
        .route("/estate/suggest", get(suggest_estate))
}

/// Search pseudonyms with the shared query language.
///
/// The same parser, the same operators and the same 422 as `/search` and
/// `/forum-search`; only the surface differs. A field from another one is an
/// error naming where it does belong, because "no results" is
/// indistinguishable from "nobody matches" and a reader has no other way to
/// learn they used the wrong box.
///
/// An empty query returns an empty page rather than every pseudonym on the
/// instance, which on a large one is a phone book and a denial of service at
/// the same time.
///
/// The `MaybeSession` extractor is declared but unused, and that is
/// deliberate. This is an anonymous surface, so nothing about the viewer
/// changes the result -- but a handler with no session extractor has no way
/// to *become* viewer-aware later without someone noticing the query needs
/// revisiting, and the route inventory asserts that a public route declares
/// its audience. The extractor is how this route states "anonymous, on
/// purpose".
async fn users_search(
    State(state): State<AppState>,
    MaybeSession(session): MaybeSession,
    Query(params): Query<UserSearchQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    if let Some(error) = private_search_denied(&state, session.as_ref()) {
        return Err(error);
    }
    let results =
        darkhold_db::search::search_users_ast(state.db(), &params.q, params.limit.clamp(1, 100))
            .await
            .map_err(search_failure)?;

    let total = results.len();
    Ok(Json(serde_json::json!({
        "total": total,
        "items": results,
    })))
}

#[derive(Debug, Deserialize)]
pub struct UserSearchQuery {
    #[serde(default)]
    q: String,
    #[serde(default = "default_limit")]
    limit: i64,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    q: String,
    #[serde(default = "default_limit")]
    limit: i64,
    /// Min word count filter (M47-05: applies user default if set).
    #[serde(default)]
    min_words: Option<i64>,
    /// Max word count filter (M47-05).
    #[serde(default)]
    max_words: Option<i64>,
    /// Sort order (M47-05: applies user default if set).
    #[serde(default)]
    sort: Option<String>,
    /// Rating ceiling (M47-05).
    #[serde(default)]
    max_rating: Option<String>,
    /// `M63-08`: return the engine's plan for this search instead of its hits.
    ///
    /// `?explain=1` — or `true`, `yes`, `on`. A boolean spelled the way a URL spells one.
    ///
    /// Not a bare `bool`: serde reads `?explain=1` as not-a-boolean and the request comes back
    /// `400`, which is a trap for the fnatural spelling and for `dh q --explain`, which sends
    /// `1` because that is what a person types.
    #[serde(default, deserialize_with = "truthy")]
    explain: bool,
}

/// Read a URL's boolean: `1|true|yes|on` and `0|false|no|off|` (empty), anything else refused
/// by name rather than silently read as false.
fn truthy<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize as _;
    let raw = String::deserialize(deserializer)?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "" | "0" | "false" | "no" | "off" => Ok(false),
        other => Err(serde::de::Error::custom(format!(
            "`explain` takes 1, true, yes or on (or 0, false, no, off); got `{other}`"
        ))),
    }
}

fn default_limit() -> i64 {
    20
}

/// Resolve search defaults from the user's settings (M47-05, spec §46.4).
///
/// Explicit query parameters override stored defaults. Defaults come from the
/// user's search_settings (per-pseud, falling back to account).
async fn resolve_search_defaults(
    state: &AppState,
    session: &crate::auth::SessionUser,
    params: &SearchQuery,
) -> (Option<i64>, Option<i64>, Option<String>, Option<String>) {
    let pseud_id = session
        .pseud_id
        .as_ref()
        .map(|p| p.as_uuid())
        .unwrap_or_else(|| session.account_id.as_uuid());

    let stored = db_settings::read_search_settings(state.db(), pseud_id)
        .await
        .unwrap_or_default();
    let mut defaults_map = std::collections::HashMap::new();
    for (k, v) in &stored {
        defaults_map.insert(k.clone(), v.clone());
    }

    let min_words = params
        .min_words
        .or_else(|| defaults_map.get("min_words").and_then(|v| v.as_i64()));
    let max_words = params
        .max_words
        .or_else(|| defaults_map.get("max_words").and_then(|v| v.as_i64()));
    let sort = params.sort.clone().or_else(|| {
        defaults_map
            .get("sort")
            .and_then(|v| v.as_str().map(String::from))
    });
    let max_rating = params.max_rating.clone().or_else(|| {
        defaults_map
            .get("max_rating")
            .and_then(|v| v.as_str().map(String::from))
    });

    (min_words, max_words, sort, max_rating)
}

/// How many distinct searches a pseud keeps (spec §9.6), and how many the UI asks for.
const HISTORY_CAP: i64 = 20;
const HISTORY_DEFAULT_LIMIT: i64 = 10;

/// The pseud a search belongs to.
///
/// `SessionUser.pseud_id` is optional — a signed-in account that has not picked a pseud yet
/// searches as the account, which is what every other per-pseud surface in this file does. One
/// helper because three call sites must agree: if the writer keyed on the pseud and the reader on
/// the account, a reader would have a history that never appears.
fn viewer_pseud(session: &crate::auth::SessionUser) -> uuid::Uuid {
    session
        .pseud_id
        .as_ref()
        .map(|p| p.as_uuid())
        .unwrap_or_else(|| session.account_id.as_uuid())
}

/// Whether this pseud wants searches recorded (`search.record_history`, default on).
///
/// Absent means on: the registry's default is `true` and a reader who has never opened settings
/// has not opted out. An unreadable settings row also means on, because failing closed would
/// silently disable a feature for everyone the moment the settings query broke, and the reader
/// would have no way to tell that from having turned it off.
async fn recording_enabled(state: &AppState, pseud_id: uuid::Uuid) -> bool {
    let stored = db_settings::read_search_settings(state.db(), pseud_id)
        .await
        .unwrap_or_default();
    stored
        .iter()
        .find(|(key, _)| key == "search.record_history")
        .and_then(|(_, value)| value.as_bool())
        .unwrap_or(true)
}

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    #[serde(default = "default_history_limit")]
    limit: i64,
}

fn default_history_limit() -> i64 {
    HISTORY_DEFAULT_LIMIT
}

/// The reader's own last searches (spec §9.6, item 31 of the reader audit).
///
/// `RequireSession`, not `MaybeSession`: an anonymous caller has no pseud to key on, and answering
/// an empty list would make "not signed in" indistinguishable from "no history yet" — the same
/// confusion this file's query parser refuses to create for a typo'd field.
///
/// With `search.record_history` off the answer is an empty list *and* `recording: false`, so the
/// reader is not shown a history that will never refill.
async fn list_history(
    State(state): State<AppState>,
    RequireSession(session): RequireSession,
    Query(params): Query<HistoryQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let pseud_id = viewer_pseud(&session);
    let recording = recording_enabled(&state, pseud_id).await;

    // The list is what is stored, whether or not recording continues. `search.record_history`
    // governs *keeping new* searches; it does not make the instance forget what it already holds.
    //
    // The first version returned an empty list once the switch was off, and that was the wrong
    // lie: the rows were still on disk, so "recording off" showed an empty history while the
    // database kept it — the one combination a privacy switch must not produce. Showing what is
    // stored and reporting `recording: false` makes the state visible, and the reader who wants
    // it gone has the Clear control two buttons away.
    let items = db_history::recent(state.db(), pseud_id, params.limit.clamp(1, HISTORY_CAP))
        .await
        .map_err(|e| ApiError(darkhold_domain::AppError::Internal(e)))?;
    Ok(Json(
        serde_json::json!({ "items": items, "recording": recording }),
    ))
}

/// Forget every recorded search (spec §9.6: cleared history is a cleared review).
///
/// No confirmation step and no undo: the reader can recreate any entry by running the search
/// again, which is exactly why a confirm dialog here would be friction without protection.
async fn clear_history(
    State(state): State<AppState>,
    RequireSession(session): RequireSession,
) -> ApiResult<Json<serde_json::Value>> {
    let pseud_id = viewer_pseud(&session);
    let cleared = db_history::clear(state.db(), pseud_id)
        .await
        .map_err(|e| ApiError(darkhold_domain::AppError::Internal(e)))?;
    Ok(Json(serde_json::json!({ "cleared": cleared })))
}

#[derive(Debug, serde::Serialize)]
pub struct SearchRelaxation {
    pub label: String,
    pub query: String,
    pub count: usize,
}

/// FS-06: on a zero-hit query, offer up to three shorter queries that actually return rows.
async fn probe_relaxation(
    state: &AppState,
    label: String,
    candidate: String,
    viewer_id: Option<&str>,
    content_filters: &[(String, String)],
    scope: &SearchFilters,
) -> Option<SearchRelaxation> {
    let rows = search_works_ast_scoped(
        state.db(),
        &candidate,
        viewer_id,
        20,
        content_filters,
        scope,
    )
    .await
    .ok()?;
    // Mutant guard: inverting this emptiness check offers empty "rescues".
    if rows.is_empty() {
        return None;
    }
    Some(SearchRelaxation {
        label,
        query: candidate,
        count: rows.len(),
    })
}

async fn zero_result_relaxations(
    state: &AppState,
    query: &str,
    viewer_id: Option<&str>,
    content_filters: &[(String, String)],
    scope: &SearchFilters,
) -> Vec<SearchRelaxation> {
    let mut out: Vec<SearchRelaxation> = Vec::new();

    for (label, candidate) in darkhold_domain::query::relaxation_candidates(query) {
        if let Some(relaxation) =
            probe_relaxation(state, label, candidate, viewer_id, content_filters, scope).await
        {
            if !out.iter().any(|r| r.query == relaxation.query) {
                out.push(relaxation);
            }
        }
        if out.len() == 3 {
            return out;
        }
    }

    // One clause can be impossible on its own. Dropping the other clauses then
    // still leaves it, so every single-clause "rescue" is empty. Remove that
    // blocker plus one more clause and name both removals.
    if out.len() < 3 {
        let clauses = darkhold_domain::query::and_clauses(query);
        for blocker in &clauses {
            let alone =
                search_works_ast_scoped(state.db(), blocker, viewer_id, 1, content_filters, scope)
                    .await
                    .map(|rows| rows.len());
            if !matches!(alone, Ok(0)) {
                continue;
            }
            for (label, candidate) in
                darkhold_domain::query::relaxation_candidates_forcing(query, blocker)
            {
                if let Some(relaxation) =
                    probe_relaxation(state, label, candidate, viewer_id, content_filters, scope)
                        .await
                {
                    if !out.iter().any(|r| r.query == relaxation.query) {
                        out.push(relaxation);
                    }
                }
                if out.len() == 3 {
                    return out;
                }
            }
            break;
        }
    }
    out
}

async fn search(
    State(state): State<AppState>,
    MaybeSession(session): MaybeSession,
    Query(params): Query<SearchQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    if let Some(error) = private_search_denied(&state, session.as_ref()) {
        return Err(error);
    }
    let viewer_id = session.as_ref().map(|s| s.account_id.to_string());
    // M47-04: load content filters for the viewer's pseud and exclude matching works.
    let filters = if let Some(ref session) = session {
        let pseud_id = session
            .pseud_id
            .as_ref()
            .map(|p| p.as_uuid())
            .unwrap_or_else(|| session.account_id.as_uuid());
        db_settings::list_content_filters(state.db(), pseud_id)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|r| (r.filter_type, r.value))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };

    // M47-05: resolve search defaults (explicit params override stored).
    //
    // M47-06b: an anonymous caller's explicit parameters used to be thrown away here — the whole
    // tuple was `(None, None, None, None)` unless there was a session, so `?max_words=` on a
    // signed-out search was resolved to nothing and then echoed back as `null`. Explicit
    // parameters are the caller's own request and apply with or without a session; only the
    // *stored* defaults need somebody to store them.
    let (min_words, max_words, sort, max_rating) = match session.as_ref() {
        Some(s) => resolve_search_defaults(&state, s, &params).await,
        None => {
            // A session-less caller has no age fact on file, so on a private
            // instance the ceiling is the one declared for anonymous readers,
            // and an explicit `?max_rating=` can only lower it.
            let ceiling = anonymous_rating_ceiling(&state, params.max_rating.as_deref());
            (
                params.min_words,
                params.max_words,
                params.sort.clone(),
                ceiling,
            )
        }
    };

    // …and they reach the statement. Before M47-06b the four values above existed only to be
    // returned in the response's `filters` object, which made the endpoint report a ceiling it
    // had never applied: the reader sets "maximum rating: general", reads `"max_rating":
    // "general"` in the reply, and gets explicit works back.
    let scope = SearchFilters {
        min_words,
        max_words,
        max_rating: max_rating.clone(),
        sort: sort.clone(),
    };

    // `M63-08`: a diagnosis, not a search. The plan comes from the engine, run against the
    // statement the search below would execute — same binds, same limit — and no hits are
    // returned, because "explain" that also searched would double the endpoint's work to
    // answer a question about the endpoint.
    if params.explain {
        let plan = darkhold_db::search::explain_search(
            state.db(),
            &params.q,
            viewer_id.as_deref(),
            params.limit,
            &filters,
            &scope,
        )
        .await
        .map_err(|e| search_failure_for(&params.q, e))?;
        return Ok(Json(serde_json::json!({
            "explain": {
                "engine": plan.engine,
                "sql": plan.sql,
                "plan": plan.lines,
                "indexes": plan.indexes,
            }
        })));
    }

    let results = search_works_ast_scoped(
        state.db(),
        &params.q,
        viewer_id.as_deref(),
        params.limit,
        &filters,
        &scope,
    )
    .await
    .map_err(|e| search_failure_for(&params.q, e))?;

    // FS-06: only a genuinely empty result set pays for relaxation probes.
    let relaxations = if results.is_empty() {
        zero_result_relaxations(&state, &params.q, viewer_id.as_deref(), &filters, &scope).await
    } else {
        Vec::new()
    };

    // §9.6 / M47-08b: record the search — AFTER it succeeded, so a 422 from the query language
    // leaves no entry (a query the parser rejected is not one the reader would want offered
    // back), and with the count the reader is about to see rather than a later recount.
    //
    // The write may not fail the search. A history is a convenience on top of a working result
    // page; turning a successful search into a 500 because a bookkeeping insert hit a lock would
    // be a worse bug than a missing history row, so the error is logged and dropped.
    if let Some(ref session) = session {
        let pseud_id = viewer_pseud(session);
        if db_history::worth_recording(&params.q) && recording_enabled(&state, pseud_id).await {
            let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
            if let Err(error) = db_history::record(
                state.db(),
                pseud_id,
                &params.q,
                results.len() as i64,
                &now,
                HISTORY_CAP,
            )
            .await
            {
                tracing::warn!(
                    error = %error,
                    "search history write failed; the search itself succeeded"
                );
            }
        }
    }

    // M71-04: a search hit names a work, so it carries where that work's text lives. One grouped query for the page.
    let mut items = serde_json::to_value(&results)
        .ok()
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default();
    let ids = super::provenance::ids_in(&items, "work_id");
    let provenance = super::provenance::for_work_ids(&state, &ids).await;
    super::provenance::attach(&mut items, "work_id", &provenance);

    // M64-10: the facets the reader can narrow with, computed over the same word window and rating ceiling the search applied.
    //
    // They describe the **catalogue under these filters**, not this page of hits — a histogram of twenty hits is a histogram of
    // a page, and the query language is not re-expressed here because a second spelling of it is how the two disagree. The
    // response says so in `facets_over` rather than leaving the reader to assume the narrower set.
    let facet_filter = darkhold_db::facets::FacetFilter {
        tag: None,
        tag_kind: None,
        title_contains: None,
        min_words,
        max_words,
        max_rating: max_rating.clone(),
    };
    let (facets, facets_computed_at) = crate::facets_cache::cached(state.db(), &facet_filter)
        .await
        .unwrap_or_else(|_| (Vec::new(), std::time::Instant::now()));

    // M71-15: the string and the panel are one state, so the response carries both halves of it.
    //
    // The reader's content filters have no field in the grammar, so they are pinned chips: a page that treated `q` as the state would lose
    // them the moment somebody edited the string, and nothing would say so. `unexpressed_note` exists so the page can say it in words.
    let mut filter_state = darkhold_domain::filter_state::FilterState {
        text: params.q.clone(),
        min_words,
        max_words,
        max_rating: max_rating.clone(),
        sort: sort.clone(),
        pinned: filters
            .iter()
            .map(
                |(kind, value)| darkhold_domain::filter_state::PinnedFilter {
                    // The filter's own type, so the panel can group `tag` apart from `warning` without a second mapping.
                    kind: kind.clone(),
                    value: value.clone(),
                    label: format!("not showing {value}"),
                    reason: "the query grammar has no field for a content filter",
                },
            )
            .collect(),
    };
    // Sorted so two searches that differ only in filter order produce the same chips.
    filter_state.pinned.sort_by(|a, b| a.value.cmp(&b.value));

    Ok(Json(serde_json::json!({
        "items": items,
        "relaxations": relaxations,
        "filters": {
            "min_words": min_words,
            "max_words": max_words,
            "sort": sort,
            "max_rating": max_rating,
        },
        "state": {
            "query": filter_state.query_string(),
            "chips": filter_state.chips(),
            "unexpressed_note": filter_state.unexpressed_note(),
        },
        "facets": facets,
        "facets_over": "Counts describe the catalogue under min_words, max_words and max_rating — not this page of hits",
        // M71-11: facet counts are memoised for a minute; the age travels so a page can say how old they are.
        "facets_computed_at_ms_ago": facets_computed_at.elapsed().as_millis() as u64,
    })))
}

async fn in_work(
    State(state): State<AppState>,
    MaybeSession(_session): MaybeSession,
    Path(id): Path<String>,
    Query(params): Query<SearchQuery>,
) -> ApiResult<Json<Vec<InWorkMatch>>> {
    let work_id: WorkId = id
        .parse()
        .map_err(|_| ApiError(darkhold_domain::AppError::NotFound { resource: "work" }))?;
    let results = search_in_work(state.db(), &work_id, &params.q)
        .await
        .map_err(|e| ApiError(darkhold_domain::AppError::Internal(e)))?;
    Ok(Json(results))
}

/// Turn a search failure into the right response.
///
/// A query the reader got wrong -- a typo'd operator, a field that belongs to
/// the forum search typed into the works search -- is `422` carrying the reason.
///
/// Public because the forum search needs the same mapping and the whole point
/// of the shared query language is that a mistake reads the same on every
/// surface. Two copies would drift, and the drift would show up as one surface
/// answering 422 and the other 500 for the identical typo.
/// It used to be an `anyhow!` string, so every one of them was a `500`: the
/// reader learned nothing and the operator saw a server fault that was neither.
///
/// Everything else stays `500`, because it is one.
pub fn search_failure(error: anyhow::Error) -> ApiError {
    search_failure_for("", error)
}

/// The same mapping, for a caller that still has the expression the reader typed.
///
/// `M63-08`: a **parse** failure becomes `QueryRejected`, which is the same `422` /
/// `VALIDATION_FAILED` a client already switches on and additionally carries the character
/// offset of the mistake in `error.query`. A render failure — a field that belongs to another
/// surface — carries no position, because there is no character to point at, and stays
/// `Validation`.
pub fn search_failure_for(expression: &str, error: anyhow::Error) -> ApiError {
    match error.downcast_ref::<SearchError>() {
        Some(search) if search.problem.is_viewer_required() => {
            ApiError(darkhold_domain::AppError::AuthRequired)
        }
        Some(search) => match search.problem.offset() {
            Some(offset) => ApiError(darkhold_domain::AppError::QueryRejected {
                message: search.problem.to_string(),
                expression: expression.to_owned(),
                offset,
            }),
            None => ApiError(darkhold_domain::AppError::Validation {
                message: search.problem.message().to_owned(),
                field_errors: Default::default(),
            }),
        },
        None => ApiError(darkhold_domain::AppError::Internal(error)),
    }
}

/// `GET /api/v1/estate/search` — the estate index, reached through this product.
///
/// The handler lives here rather than in `estate_search.rs` because the route inventory reads the
/// file the `.route(` call names, and a handler it cannot find with `State<AppState>` is a table row
/// that proves nothing. The work is still `estate_search::rows`.
async fn search_estate(
    State(_state): State<AppState>,
    MaybeSession(_session): MaybeSession,
    Query(params): Query<crate::estate_search::SearchParams>,
) -> axum::response::Response {
    crate::estate_search::rows(&params.q, params.limit, params.site.as_deref()).await
}

/// `GET /api/v1/estate/suggest` — completions from the estate index, silent when it is down.
async fn suggest_estate(
    State(_state): State<AppState>,
    MaybeSession(_session): MaybeSession,
    Query(params): Query<crate::estate_search::SuggestParams>,
) -> axum::response::Response {
    crate::estate_search::suggestions(&params.q, params.limit, params.site.as_deref()).await
}
