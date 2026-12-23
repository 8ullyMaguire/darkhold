//! The work page, rendered as a document (ADR 0006, M71-20).
//!
//! A work page is the most-linked page on an archive. It is what a reader sends to a friend, what a link preview
//! unfurls, what a crawler indexes, and what a person lands on from a search result. Until now all four of those got the
//! SPA shell and nothing else.
//!
//! What it renders: the title, the credited people and their roles, the work's own status (rating, completion, length,
//! language, discussion), the summary, its tags as links, its warnings, a table of contents of the readable units and the
//! primary action — *start reading* — pointing at the first readable unit's reader page. Every one of those is a link a
//! reader can follow with JavaScript off.
//!
//! What it refuses to render: a work the reader may not see. `reading_decision` is the same function the API and the
//! reader use, so the page cannot drift from them. A denial is a **404 page**, not a 403 and not a sign-in wall: §8.9
//! says a work's existence is not disclosed, and a page that says "sign in to see this" has disclosed it.
//!
//! A record whose text is held (`MetadataOnly` — a restricted work, `works.gated_metadata_public`, or
//! `works.anonymous_metadata_public`) renders the same page with [`Access::Locked`]: no reading link, no unit href
//! (a link the reader cannot open is the dead-location case §8.13), and one sentence that the text is for signed-in
//! readers.
//!
//! What it does not render: the metrics aggregate when the owner has not published it (§9.5), the tags when there are
//! none, the warnings when there are none, the contents when no unit is readable. Absent, not empty (§8.11).

use axum::extract::{OriginalUri, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::Router;

use crate::assets;
use crate::auth::MaybeSession;
use crate::routes::document as docs;
use crate::routes::provenance::Provenance;
use crate::routes::works::{
    actor_for, parse_work_id, reading_decision_publishing_metadata, Reading,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/works/{id}", get(work_page))
        .route("/isbn/{isbn}", get(isbn_redirect))
}

/// `GET /isbn/{isbn}` — resolve a public ISBN claim to the work page that claims it. This is the
/// link Atlas renders for a book record; an unclaimed or private work is the same 404 page as a
/// missing work (§8.9), never a redirect that names a work id.
async fn isbn_redirect(
    State(state): State<AppState>,
    MaybeSession(session): MaybeSession,
    Path(isbn): Path<String>,
) -> Response {
    if let Ok(Some(identifier)) =
        darkhold_db::identifier::lookup(state.db(), commons_identify::Scheme::Isbn, &isbn).await
    {
        if let Some(work_id) = identifier.work_id {
            if let Ok(work_id) = parse_work_id(&work_id) {
                if let Ok(Some(work)) = darkhold_db::content::find_work(state.db(), work_id).await {
                    let contributors =
                        darkhold_db::collaboration::contributors_for_work(state.db(), work_id)
                            .await
                            .unwrap_or_default();
                    let actor = actor_for(session.as_ref());
                    if matches!(
                        reading_decision_publishing_metadata(
                            &state,
                            actor.as_ref(),
                            &work,
                            &contributors
                        )
                        .await,
                        Reading::Contributor | Reading::Public | Reading::MetadataOnly
                    ) {
                        return Redirect::to(&format!("/works/{}", work.id)).into_response();
                    }
                }
            }
        }
    }
    not_found(&state, "No work claims that ISBN.").await
}

/// Importer summaries can carry literal `<p>` tags. This page deliberately renders them as TEXT —
/// never as author HTML — so the tags are removed rather than escaped into the reader's face.
fn plain_summary(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .trim()
        .to_string()
}

pub(crate) fn grouped_count(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut parts = Vec::new();
    let mut rest = digits.as_str();
    while rest.len() > 3 {
        let (head, tail) = rest.split_at(rest.len() - 3);
        parts.push(tail.to_string());
        rest = head;
    }
    parts.push(rest.to_string());
    parts.reverse();
    parts.join(",").to_string()
}

#[allow(clippy::items_after_test_module)]
#[cfg(test)]
mod r05_tests {
    use super::{grouped_count, plain_summary};

    #[test]
    fn importer_markup_does_not_reach_the_reader_as_text() {
        let raw = "<p>Just trying out for fun, updates will be sporadic</p>\n\nSecond &amp; final <b>line</b>.";
        let out = plain_summary(raw);
        assert_eq!(
            out,
            "Just trying out for fun, updates will be sporadic\n\nSecond & final line."
        );
    }

    #[test]
    fn counts_are_grouped_for_reading() {
        assert_eq!(grouped_count(5367), "5,367");
        assert_eq!(grouped_count(12), "12");
    }
}

async fn work_page(
    State(state): State<AppState>,
    MaybeSession(session): MaybeSession,
    Path(raw): Path<String>,
    OriginalUri(uri): OriginalUri,
) -> Response {
    // A signed-in reader keeps the application (ADR 0006): this page is the half that has to work without it, and a
    // member's own tools -- kudos, bookmarks, edit -- live in the SPA. The document is the fallback, not the
    // replacement, so a build without assets still answers with content rather than nothing.
    if session.is_some() {
        let shell = assets::serve(State(state.clone()), uri).await;
        if shell.status() == StatusCode::OK {
            return shell;
        }
    }

    let Ok(work_id) = parse_work_id(&raw) else {
        return not_found(&state, "That work does not exist.").await;
    };
    let Ok(Some(work)) = darkhold_db::content::find_work(state.db(), work_id).await else {
        return not_found(&state, "That work does not exist.").await;
    };
    let contributors = darkhold_db::collaboration::contributors_for_work(state.db(), work_id)
        .await
        .unwrap_or_default();
    let actor = actor_for(session.as_ref());

    // The *record* variant: this page hands out metadata, not text, and it is the same decision the public API's
    // work endpoint makes — so the document and the JSON cannot disagree about who may see a work exists.
    match reading_decision_publishing_metadata(&state, actor.as_ref(), &work, &contributors).await {
        Reading::Contributor | Reading::Public => details(&state, &work, Access::Readable).await,
        // The record is published and the text is not: restricted, a gated body, or an anonymous
        // guest under `works.anonymous_metadata_public`. The page describes the work and says
        // plainly that its text is held, with no link into a chapter the reader cannot open.
        Reading::MetadataOnly => details(&state, &work, Access::Locked).await,
        // Denied covers "does not exist", "not yours" and "sign in": all three answer with the same page, because a
        // distinguishable answer would disclose the work (§8.9).
        Reading::Denied(_) => not_found(&state, "That work does not exist.").await,
    }
}

/// Whether the reader may follow the chapters, or only be told their names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    Readable,
    /// The record is public and the text is held: no "Start reading", no unit link.
    Locked,
}

/// A published work the actor may read — or, when [`Access::Locked`], a record whose text is held.
async fn details(state: &AppState, work: &darkhold_db::content::Work, access: Access) -> Response {
    let db = state.db();
    let units = darkhold_db::content::units_for_work(db, work.id)
        .await
        .unwrap_or_default();
    let readable: Vec<_> = units
        .iter()
        .filter(|unit| unit.current_revision_id.is_some())
        .collect();
    let words: i64 = readable.iter().map(|unit| unit.word_count).sum();
    let authors = darkhold_db::collaboration::public_contributors(db, work.id)
        .await
        .unwrap_or_default();
    // `tag_names_for_work`, not `tags_for_work`: the latter answers node ids, and a page that printed identifiers
    // where a reader expects words would be worse than one with no tags at all.
    let tags = darkhold_db::taxonomy::tag_names_for_work(db, &work.id.to_string())
        .await
        .unwrap_or_default();
    let warnings = darkhold_db::taxonomy::list_work_warnings(db, &work.id.to_string())
        .await
        .unwrap_or_default();
    let characters = darkhold_db::work_characters::characters_for_work(db, &work.id.to_string())
        .await
        .unwrap_or_default();
    let relationships =
        darkhold_db::work_characters::relationships_for_work(db, &work.id.to_string())
            .await
            .unwrap_or_default();
    let isbns: Vec<_> = darkhold_db::identifier::for_work(db, &work.id.to_string())
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|identifier| identifier.scheme == commons_identify::Scheme::Isbn)
        .collect();
    let metrics = if work.show_public_ratings {
        darkhold_db::work_metrics::get_metrics(db, &work.id)
            .await
            .ok()
    } else {
        None
    };

    let stylesheet = assets::app_stylesheet(state).await;
    let site = state.config().site.name.clone();

    let mut page = docs::shell_active(
        &site,
        &format!("{} — {site}", work.title),
        stylesheet.as_deref(),
        Some("/discover"),
        Some(work.summary.as_str()),
    );

    page.open("main", &[("id", "main")]);
    page.open("article", &[("class", "work")]);
    page.open("h1", &[]).text(&work.title).close("h1");
    // Public catalogue claim: an ISBN attached to this work points at the book's Atlas record,
    // where the reader can compare metadata. The reverse direction is Atlas's `/isbn/{isbn}` link.
    if !isbns.is_empty() {
        page.open("p", &[("class", "catalogue-identifier")])
            .text("Catalogue: ");
        for (index, identifier) in isbns.iter().enumerate() {
            if index > 0 {
                page.text(" · ");
            }
            let href = format!(
                "https://atlas.polarisocial.xyz/b/isbn/{}",
                path_segment(&identifier.value)
            );
            page.open(
                "a",
                &[("href", &href), ("data-atlas-isbn", &identifier.value)],
            )
            .text(&format!("Atlas: {}", identifier.value))
            .close("a");
        }
        page.close("p");
    }

    // ── credits: everybody who wrote it, with the role they wrote it in ──
    if !authors.is_empty() {
        page.open("p", &[("class", "byline")]).text("by ");
        for (index, (handle, display_name, role)) in authors.iter().enumerate() {
            if index > 0 {
                page.text(", ");
            }
            let name = if display_name.trim().is_empty() {
                handle.as_str()
            } else {
                display_name.as_str()
            };
            page.open("a", &[("href", &format!("/people/{handle}"))])
                .text(name)
                .close("a");
            if role != "owner" && role != "author" {
                page.text(&format!(" ({})", role.replace('_', " ")));
            }
        }
        page.close("p");
    }

    // ── status line: only the facts that are set ──
    let mut status = Vec::new();
    if !work.rating.is_empty() {
        status.push(match work.rating.as_str() {
            "general" => "General audiences".to_string(),
            other => other.replace('_', " "),
        });
    }
    if !work.completion.is_empty() {
        status.push(work.completion.replace('_', " "));
    }
    if words > 0 {
        status.push(format!("{} words", grouped_count(words)));
    }
    if readable.len() > 1 {
        status.push(format!("{} chapters", readable.len()));
    }
    if !work.language.is_empty() {
        status.push(match work.language.as_str() {
            "en" => "English".to_string(),
            other => other.to_string(),
        });
    }
    if !status.is_empty() {
        page.open("p", &[("class", "status")])
            .text(&status.join(" · "))
            .close("p");
    }

    // ── where the text lives (M71-04) ────────────────────────────────────
    //
    // One sentence, in the same vocabulary the API uses, because a reader deciding whether to click deserves to know
    // whether the click opens a chapter here or sends them elsewhere.
    let word = crate::routes::provenance::for_work_ids(state, &[work.id.to_string()])
        .await
        .get(&work.id.to_string())
        .copied()
        .unwrap_or(Provenance::Known);
    // A locked record does not tell a guest "Readable here" while the chapter links are withheld.
    let word = if access == Access::Locked && word == Provenance::Hosted {
        Provenance::HostedLocked
    } else {
        word
    };
    let sentence = match word {
        Provenance::Hosted => "Readable here — this instance holds the text.",
        Provenance::HostedLocked => "The text is held by this instance.",
        Provenance::Referenced => "This instance catalogues the work; the text is not stored here.",
        Provenance::Known => "Catalogued here; no text yet.",
    };
    page.open("p", &[("class", "provenance")])
        .text(sentence)
        .close("p");

    if access == Access::Locked {
        page.open("p", &[("class", "held")])
            .text("This work's text is held. Its record is public; the text is for signed-in readers. ")
            // The SPA's sign-in page is `/sign-in`; `/auth/sign-in` is the API's prefix and has no page behind it.
            .open("a", &[("href", "/sign-in")])
            .text("Sign in")
            .close("a")
            .text(" to read.")
            .close("p");
    }

    // ── the work dossier (UIR-3): fixed facts, decision words, the unknown, and the export door ──
    // Every absent fact is named `unmeasured`; no taste claim is inferred from tags or ranking signals.
    let completion = if work.completion.trim().is_empty() {
        "unmeasured".to_string()
    } else {
        work.completion.replace('_', " ")
    };
    let rating = match work.rating.as_str() {
        "general" => "General audiences".to_string(),
        "" => "unmeasured".to_string(),
        other => other.replace('_', " "),
    };
    let warning_words = if warnings.is_empty() {
        "unmeasured".to_string()
    } else {
        warnings
            .iter()
            .map(|warning| warning.canonical.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let character_words = if characters.is_empty() {
        "unmeasured".to_string()
    } else {
        format!("{} named", characters.len())
    };
    let relationship_words = if relationships.is_empty() {
        "unmeasured".to_string()
    } else {
        format!("{} claimed", relationships.len())
    };
    let availability = if readable.is_empty() {
        "Reference only · text not held"
    } else if access == Access::Locked {
        "Text held · signed-in readers"
    } else {
        "Readable here"
    };
    let length_words = if words > 0 {
        format!("{} words", grouped_count(words))
    } else {
        "unmeasured".to_string()
    };
    let parts_words = if readable.is_empty() {
        "unmeasured".to_string()
    } else {
        readable.len().to_string()
    };
    page.open("section", &[("class", "dossier")]);
    page.open("h2", &[]).text("Work facts").close("h2");
    page.open("dl", &[]);
    let facts: [(&str, Option<String>); 11] = [
        ("Source", None),
        ("Last source update", None),
        ("Words", Some(length_words)),
        ("Parts", Some(parts_words)),
        ("Completion", Some(completion.clone())),
        ("Rating", Some(rating)),
        ("Warnings", (!warnings.is_empty()).then_some(warning_words)),
        (
            "Relationships",
            (!relationships.is_empty()).then_some(relationship_words),
        ),
        (
            "Characters",
            (!characters.is_empty()).then_some(character_words),
        ),
        ("Availability", Some(availability.to_string())),
        ("Evidence", Some(sentence.to_string())),
    ];
    let mut measured: Vec<(&str, String)> = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for (label, value) in facts {
        match value {
            Some(value) => measured.push((label, value)),
            None => missing.push(label),
        }
    }
    if !missing.is_empty() {
        let listed = missing
            .iter()
            .map(|label| label.to_lowercase())
            .collect::<Vec<_>>()
            .join(", ");
        measured.push(("Facts not measured", format!("{listed} not measured here.")));
    }
    for (label, value) in measured {
        page.open("dt", &[]).text(label).close("dt");
        page.open("dd", &[]).text(&value).close("dd");
    }
    page.close("dl");

    let choose = [
        if completion == "complete" {
            "You want a completed work."
        } else {
            "You want a work that is still in progress."
        },
        if words > 0 {
            "You want a measured length."
        } else {
            "You want a length that has been measured."
        },
        if warnings.is_empty() {
            "You want no warnings recorded here."
        } else {
            "You want the recorded warnings."
        },
    ];
    let avoid = [
        "You need a different completion state.",
        "You need a different length.",
        "You need a different warning profile.",
    ];
    page.open("h2", &[]).text("Choose this if").close("h2");
    page.open("ul", &[]);
    for line in choose {
        page.open("li", &[]).text(line).close("li");
    }
    page.close("ul");
    page.open("h2", &[]).text("Avoid this if").close("h2");
    page.open("ul", &[]);
    for line in avoid {
        page.open("li", &[]).text(line).close("li");
    }
    page.close("ul");
    page.open("h2", &[]).text("Biggest unknown").close("h2");
    page.open("p", &[])
        .text("The source and its last update are unmeasured; no source row supplies them.")
        .close("p");
    page.open("h2", &[]).text("Export work").close("h2");
    page.open("p", &[])
        .open("a", &[("href", "/exports")])
        .text("Choose an export format")
        .close("a")
        .text(" — sign in is required to start an export.")
        .close("p");
    page.close("section");

    // ── the primary action, before the summary: a reader who already knows what this is should not scroll ──
    if access == Access::Readable {
        if let Some(first) = readable.first() {
            page.open("p", &[("class", "start")])
                .open(
                    "a",
                    &[
                        ("class", "start-link"),
                        ("href", &format!("/works/{}/units/{}", work.id, first.id)),
                    ],
                )
                .text("Start reading")
                .close("a")
                .close("p");
        }
    }

    if !work.summary.trim().is_empty() {
        page.open("section", &[("class", "summary")]);
        for paragraph in work.summary.split("\n\n") {
            let paragraph = paragraph.trim();
            if !paragraph.is_empty() {
                let paragraph = plain_summary(paragraph);
                if !paragraph.is_empty() {
                    page.open("p", &[]).text(&paragraph).close("p");
                }
            }
        }
        page.close("section");
    }

    if !warnings.is_empty() {
        page.open("section", &[("class", "warnings")]);
        page.open("h2", &[]).text("This work contains").close("h2");
        page.open("ul", &[]);
        for warning in &warnings {
            page.open("li", &[])
                .text(&warning.canonical)
                .text(&format!(" — {}", warning.depiction.replace('_', " ")))
                .close("li");
        }
        page.close("ul");
        page.close("section");
    }

    if !tags.is_empty() {
        page.open("section", &[("class", "tags")]);
        page.open("h2", &[]).text("Tags").close("h2");
        page.open("ul", &[("class", "tag-list")]);
        for tag in &tags {
            page.open("li", &[])
                .open("a", &[("href", &tag_href(tag))])
                .text(tag)
                .close("a")
                .close("li");
        }
        page.close("ul");
        page.close("section");
    }

    if !readable.is_empty() {
        page.open("section", &[("class", "contents")]);
        page.open("h2", &[]).text("Contents").close("h2");
        page.open("ol", &[]);
        for unit in &readable {
            let title = unit_title(unit);
            page.open("li", &[]);
            match access {
                Access::Readable => {
                    page.open(
                        "a",
                        &[("href", &format!("/works/{}/units/{}", work.id, unit.id))],
                    )
                    .text(&title)
                    .close("a");
                }
                // A locked record names its chapters and links none: a link the reader cannot
                // open is the dead-location failure §8.13 names.
                Access::Locked => {
                    page.text(&title);
                }
            }
            if unit.word_count > 0 {
                page.text(&format!(" — {} words", grouped_count(unit.word_count)));
            }
            page.close("li");
        }
        page.close("ol");
        page.close("section");
    }

    // ── the aggregate, only where the owner published it, and with its counts rather than a score (§9.5) ──
    if let Some(metrics) = metrics {
        let mut parts = Vec::new();
        if metrics.kudos > 0 {
            parts.push(format!("{} kudos", metrics.kudos));
        }
        if metrics.bookmarks > 0 {
            parts.push(format!("{} bookmarks", metrics.bookmarks));
        }
        if metrics.complete_reads > 0 {
            parts.push(format!("{} complete reads", metrics.complete_reads));
        }
        if metrics.reviews > 0 {
            parts.push(format!("{} reviews", metrics.reviews));
        }
        if !parts.is_empty() {
            page.open("p", &[("class", "metrics")])
                .text(&parts.join(" · "))
                .close("p");
        }
    }

    if !work.discussion_mode.is_empty() && work.discussion_mode != "disabled" {
        page.open("p", &[("class", "discussion")])
            .text(&format!(
                "Discussion: {}",
                work.discussion_mode.replace('_', " ")
            ))
            .close("p");
    }

    page.close("article");
    page.close("main");
    page.close("body");
    page.close("html");
    docs::page_response(page)
}

/// A refusal, rendered by the shared document shell so every document page answers the same way (§8.9).
async fn not_found(state: &AppState, message: &str) -> Response {
    let site = state.config().site.name.clone();
    let stylesheet = assets::app_stylesheet(state).await;
    docs::not_found(&site, message, stylesheet.as_deref())
}

fn unit_title(unit: &darkhold_db::content::Unit) -> String {
    if unit.title.trim().is_empty() {
        format!("Chapter {}", unit.order_key)
    } else {
        unit.title.clone()
    }
}

/// A path segment encoded like a URL path segment (spaces `%20`, everything outside unreserved
/// characters percent-encoded). Identifiers are canonical today, but a future scheme's character
/// set must not be assumed to be URL-safe.
fn path_segment(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'~' | b'.' => {
                out.push(*byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// A tag's browse URL. Tags are authored words and may hold spaces; `%20` is the only encoding the browse route needs
/// because it parses the path segment, not a query string.
fn tag_href(tag: &str) -> String {
    let mut out = String::from("/tags/");
    for byte in tag.as_bytes() {
        match byte {
            b' ' => out.push_str("%20"),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'~' | b'.' => {
                out.push(*byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}
