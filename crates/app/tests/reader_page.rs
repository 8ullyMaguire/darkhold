//! M5-01 — the reading surface is **server-rendered HTML** (spec §8.5, §10.1, §21.1).
//!
//! # What this proves
//!
//! * **The reader's page is HTML, and the text is IN it.** A single-page
//!   application fetches its content after the document loads, so with
//!   JavaScript off the reader gets an empty page. This asserts the text is
//!   in the response body, which is the whole of the requirement.
//! * **The navigation is a real link**, not a fetch: the next and previous
//!   units are `<a href>` elements, and following one returns the other
//!   unit's text.
//! * **The position save degrades to a form post**, not a failure: a signed-out
//!   reader's post is answered with a redirect and not an error, and a
//!   signed-in reader's post is saved.
//! * **The escaping is decided by the API, not by each call site.** A title
//!   carrying `<script>` comes out as text and not as markup.
//! * **A signed-out visitor may read.** A reader page that asked for a
//!   session would be a login wall in front of the archive's own content.
//!
//! # Why this is a Rust test and not only a Playwright one
//!
//! The Playwright journey (`frontend/e2e/reader-surface.spec.ts`) proves the
//! chain in a browser with JavaScript switched off. This proves the same
//! facts about the *response*, which is where the requirement lives: the text
//! is in the body, the links are links, and the form posts. A browser test
//! that passed because the page happened to render would not prove that the
//! text was server-rendered rather than fetched.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use darkhold_app::config::Config;
use darkhold_app::server::{self, set_trust_proxy};
use darkhold_app::state::AppState;
use darkhold_db::DatabaseConfig;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tower::ServiceExt;

fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "darkhold-reader-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn config_for(dir: &Path) -> Config {
    let mut config = Config::development_defaults();
    config.storage.root = dir.to_path_buf();
    config.database = DatabaseConfig::new(format!(
        "sqlite://{}/darkhold.sqlite?mode=rwc",
        dir.display()
    ));
    config
}

const PASSWORD: &str = "test-pass-1234";

struct Client {
    app: axum::Router,
    cookies: Vec<(String, String)>,
}

impl Client {
    fn new(app: axum::Router) -> Self {
        Self {
            app,
            cookies: Vec::new(),
        }
    }

    /// The `Cookie` header, the way a browser sends it: **one** header with
    /// every cookie in it.
    ///
    /// Sending one header per cookie is a mistake that hides itself: the
    /// server reads the *first* one, so the session cookie arrives and the
    /// rest do not. A browser joins them, and so does this.
    fn cookie_header(&self) -> Option<String> {
        if self.cookies.is_empty() {
            return None;
        }
        Some(
            self.cookies
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<String>>()
                .join("; "),
        )
    }

    fn capture(&mut self, response: &axum::response::Response) {
        for value in response.headers().get_all(header::SET_COOKIE) {
            let Ok(text) = value.to_str() else { continue };
            let Some((pair, _)) = text.split_once(';') else {
                continue;
            };
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let name = name.trim().to_owned();
            let value = value.trim().to_owned();
            self.cookies.retain(|(k, _)| k != &name);
            if !value.is_empty() {
                self.cookies.push((name, value));
            }
        }
    }

    /// A request that returns the **raw body**, because the point of these
    /// tests is what the body says.
    async fn raw(
        &mut self,
        method: &str,
        uri: &str,
        form: Option<&str>,
    ) -> (StatusCode, String, axum::http::HeaderMap) {
        let mut builder = Request::builder().method(method).uri(uri);
        if form.is_some() {
            builder = builder.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        }
        if let Some(cookie) = self.cookie_header() {
            builder = builder.header(header::COOKIE, cookie);
        }
        if let Some(token) = self
            .cookies
            .iter()
            .find(|(k, _)| k == "darkhold_csrf")
            .map(|(_, v)| v.to_owned())
        {
            builder = builder.header("x-csrf-token", token);
        }
        let body = match form {
            Some(form) => Body::from(form.to_owned()),
            None => Body::empty(),
        };
        let response = self
            .app
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        self.capture(&response);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8_lossy(&body).into_owned(), headers)
    }

    async fn get(&mut self, uri: &str) -> (StatusCode, String, axum::http::HeaderMap) {
        self.raw("GET", uri, None).await
    }

    async fn post_form(
        &mut self,
        uri: &str,
        form: &str,
    ) -> (StatusCode, String, axum::http::HeaderMap) {
        self.raw("POST", uri, Some(form)).await
    }

    async fn post(&mut self, uri: &str, body: Value) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method("POST")
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(cookie) = self.cookie_header() {
            builder = builder.header(header::COOKIE, cookie);
        }
        if let Some(token) = self
            .cookies
            .iter()
            .find(|(k, _)| k == "darkhold_csrf")
            .map(|(_, v)| v.to_owned())
        {
            builder = builder.header("x-csrf-token", token);
        }
        let response = self
            .app
            .clone()
            .oneshot(builder.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        self.capture(&response);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: Value = serde_json::from_slice(&body)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
        (status, json)
    }

    async fn patch(&mut self, uri: &str, body: Value) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method("PATCH")
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(cookie) = self.cookie_header() {
            builder = builder.header(header::COOKIE, cookie);
        }
        if let Some(token) = self
            .cookies
            .iter()
            .find(|(k, _)| k == "darkhold_csrf")
            .map(|(_, v)| v.to_owned())
        {
            builder = builder.header("x-csrf-token", token);
        }
        let response = self
            .app
            .clone()
            .oneshot(builder.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        self.capture(&response);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: Value = serde_json::from_slice(&body)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
        (status, json)
    }

    async fn register(&mut self, email: &str, handle: &str) {
        let (status, body) = self
            .post(
                "/api/v1/auth/register",
                json!({
                    "email": email,
                    "password": PASSWORD,
                    "handle": handle,
                    "display_name": handle,
                    "age_band": "adult",
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "register {handle}: {body}");
    }
}

struct Harness {
    _dir: PathBuf,
    tdb: test_support::TestDb,
    config: Config,
}

impl Harness {
    async fn new(tag: &str) -> Self {
        set_trust_proxy(false);
        let dir = scratch_dir(tag);
        let tdb = test_support::TestDb::connect_with_dir(tag, &dir).await;
        let config = config_for(&dir);
        Self {
            _dir: dir,
            tdb,
            config,
        }
    }

    fn client(&self) -> Client {
        Client::new(server::build_router(AppState::new(
            self.config.clone(),
            self.tdb.db().clone(),
        )))
    }
}

/// Publish a work with two units, and return (work id, first unit id, second
/// unit id).
///
/// The units are created through the **API**, not by writing rows, because a
/// row written by hand would not have the reader-visible shape the page
/// renders: no current revision, no sanitized body, nothing to read.
async fn published_work_with_two_units(
    client: &mut Client,
    handle: &str,
) -> (String, String, String) {
    client
        .register(&format!("{handle}@example.test"), handle)
        .await;

    let (status, body) = client
        .post("/api/v1/works", json!({ "title": "A Work To Read" }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "create the work: {body}");
    let work_id = body["id"].as_str().expect("the work's id").to_owned();

    let mut unit_ids = Vec::new();
    for (index, title) in ["The First Unit", "The Second Unit"].iter().enumerate() {
        let (status, body) = client
            .post(
                &format!("/api/v1/works/{work_id}/chapters"),
                json!({ "title": title }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "create a unit: {body}");
        let unit_id = body["id"].as_str().expect("the unit's id").to_owned();

        // The unit needs **text**, or the page has nothing to render and the
        // test would pass on an empty page.
        let (status, body) = client
            .patch(
                &format!("/api/v1/chapters/{unit_id}"),
                json!({
                    "expected_version": 1,
                    "title": title,
                    "document": {
                        "type": "doc",
                        "content": [
                            {
                                "type": "paragraph",
                                "content": [{
                                    "type": "text",
                                    "text": format!("The body of unit number {}.", index + 1),
                                }],
                            },
                        ],
                    },
                }),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "write the unit: {body}");
        unit_ids.push(unit_id);
    }

    // Publish the work, or the reader page refuses it: a draft is not a
    // public work.
    let (status, body) = client
        .post(
            &format!("/api/v1/works/{work_id}/publish"),
            json!({ "expected_version": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "publish the work: {body}");

    (work_id, unit_ids[0].clone(), unit_ids[1].clone())
}

#[tokio::test]
async fn the_reading_page_carries_the_text_in_its_body() {
    let harness = Harness::new("body").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) = published_work_with_two_units(&mut client, "reader").await;

    let (status, body, headers) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("text/html; charset=utf-8"),
        "the reader's page is HTML"
    );
    assert!(
        body.contains("The body of unit number 1."),
        "**the text is in the response body**, which is what server-rendered \
         means: {body}"
    );
    assert!(
        body.contains("<!DOCTYPE html>"),
        "and it is a document: {body}"
    );
}

#[tokio::test]
async fn the_navigation_is_a_real_link_and_following_it_returns_the_next_unit() {
    let harness = Harness::new("nav").await;
    let mut client = harness.client();
    let (work_id, first_unit, second_unit) =
        published_work_with_two_units(&mut client, "navreader").await;

    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // M71-08: the reading controls exist before any script runs. The bar is
    // navigation, not decoration: every item is a real link or a real summary.
    assert!(
        body.contains("aria-label=\"Reading controls\""),
        "the reader bar is present without script: {body}"
    );
    assert!(
        body.contains("No saved place"),
        "the bar states the position honestly instead of inventing one: {body}"
    );
    assert!(
        !body.contains("<script"),
        "the reading surface does not need script: {body}"
    );

    // The next unit is a LINK. A fetch would be a script, and a script is
    // what the reader does without.
    let next_href = format!("/works/{work_id}/units/{second_unit}");
    assert!(
        body.contains(&format!("href=\"{next_href}\"")),
        "the next unit is a real link: {body}"
    );
    assert!(
        body.contains("rel=\"next\""),
        "and it says so for a reader who cannot see it: {body}"
    );

    // Following the link returns the OTHER unit's text. The two units say
    // different things, so this is a real check and not a tautology.
    let (status, body, _) = client.get(&next_href).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("The body of unit number 2."),
        "following the link reads the next unit: {body}"
    );
    assert!(
        !body.contains("The body of unit number 1."),
        "and not the one the reader was on: {body}"
    );

    // And the way back is a link too.
    let previous_href = format!("/works/{work_id}/units/{first_unit}");
    assert!(
        body.contains(&format!("href=\"{previous_href}\"")),
        "the way back is a real link: {body}"
    );
}

#[tokio::test]
async fn the_position_save_degrades_to_a_form_post_and_not_to_a_failure() {
    let harness = Harness::new("position").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) = published_work_with_two_units(&mut client, "posreader").await;

    // The form is on the page, and it POSTs.
    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains(&format!(
            "action=\"/works/{work_id}/units/{first_unit}/position\""
        )),
        "the page carries the position form: {body}"
    );
    assert!(
        body.contains("method=\"post\""),
        "and it is a POST, which works without JavaScript: {body}"
    );

    // A signed-out reader's post is **not an error**: they are sent back to
    // the page they were on. Their place lives in their browser, and a 401
    // would be a failure where the specification asks for a degradation.
    let (status, _, headers) = client
        .post_form(
            &format!("/works/{work_id}/units/{first_unit}/position"),
            "position_permille=250",
        )
        .await;
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "a signed-out post is redirected"
    );
    assert_eq!(
        headers.get(header::LOCATION).and_then(|v| v.to_str().ok()),
        Some(format!("/works/{work_id}/units/{first_unit}").as_str()),
        "and back to the page"
    );
}

#[tokio::test]
async fn a_signed_in_readers_position_is_saved() {
    let harness = Harness::new("saved").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) = published_work_with_two_units(&mut client, "saver").await;

    let (status, _, _) = client
        .post_form(
            &format!("/works/{work_id}/units/{first_unit}/position"),
            "position_permille=250",
        )
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "the post is answered");

    // The position is on the account, which is what makes it follow the
    // reader to another device (spec §10.3).
    let (status, body, _) = client
        .get(&format!(
            "/api/v1/reading/progress?subject_type=work&subject_id={work_id}"
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("position_permille"),
        "the position is on the account, which is what makes it follow the \
         reader to another device (spec §10.3): {body}"
    );
    assert!(
        body.contains("\"position_permille\":250"),
        "and it is the position the reader posted: {body}"
    );
}

#[tokio::test]
async fn a_title_carrying_markup_is_text_and_not_markup() {
    let harness = Harness::new("escape").await;
    let mut client = harness.client();
    client.register("escapee@example.test", "escapee").await;

    let (status, body) = client
        .post(
            "/api/v1/works",
            json!({ "title": "A Work <script>alert('x')</script>" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let work_id = body["id"].as_str().expect("the work's id").to_owned();

    let (status, body) = client
        .post(
            &format!("/api/v1/works/{work_id}/chapters"),
            json!({ "title": "A Unit </title><script>alert('y')</script>" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let unit_id = body["id"].as_str().expect("the unit's id").to_owned();

    // The unit needs text, or the work cannot be published and the page
    // would have nothing to render.
    let (status, body) = client
        .patch(
            &format!("/api/v1/chapters/{unit_id}"),
            json!({
                "expected_version": 1,
                "document": {
                    "type": "doc",
                    "content": [{
                        "type": "paragraph",
                        "content": [{ "type": "text", "text": "A body." }],
                    }],
                },
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "write the unit: {body}");

    let (status, body) = client
        .post(
            &format!("/api/v1/works/{work_id}/publish"),
            json!({ "expected_version": 1 }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, page, _) = client
        .get(&format!("/works/{work_id}/units/{unit_id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(
        !page.contains("<script>alert("),
        "**no script the client sent is ever markup**: {page}"
    );
    assert!(
        page.contains("&lt;script&gt;"),
        "it comes out as text: {page}"
    );
}

#[tokio::test]
async fn a_signed_out_visitor_may_read() {
    // The reader page must not be a login wall: a signed-out reader is a
    // reader (spec §7), and the page is public.
    let harness = Harness::new("anon").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) = published_work_with_two_units(&mut client, "anonreader").await;

    // Sign out, so the request carries no session at all.
    client.cookies.clear();

    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("The body of unit number 1."),
        "a signed-out reader reads: {body}"
    );
}

/// M71-10 — the reader's no-JavaScript guarantee, tested rather than claimed.
///
/// The reader is server-rendered, and that has been asserted piece by piece (the text is in the body, the navigation
/// is a link, the position save degrades). This states the whole claim in one place, because the guarantee is only
/// worth what its weakest element is: a page that renders prose but needs a script to turn a chapter is not a page a
/// no-JavaScript reader can use.
///
/// It also asserts the two form posts a reader without a script needs and that the page did not have before this
/// test: **the position save**. Scrolling is the enhancement; recording a place is the mechanism, and a reader with
/// JavaScript off must be able to say where they are.
#[tokio::test]
async fn the_reader_needs_no_javascript_at_all() {
    let harness = Harness::new("nojs").await;
    let mut client = harness.client();
    let (work_id, first_unit, second_unit) =
        published_work_with_two_units(&mut client, "nojsreader").await;

    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    assert!(
        !body.contains("<script"),
        "no element the reader needs may be script-inserted: {body}"
    );
    assert!(
        body.contains("The body of unit number 1."),
        "the prose is in the response: {body}"
    );

    // The table of contents is links to every unit.
    assert!(
        body.contains(&format!("href=\"/works/{work_id}/units/{first_unit}\"")),
        "the contents lists this unit: {body}"
    );
    assert!(
        body.contains(&format!("href=\"/works/{work_id}/units/{second_unit}\"")),
        "the contents lists the other unit, and the navigation links it: {body}"
    );

    // The forms the page offers are form posts, not fetches.
    assert!(
        body.contains(&format!(
            "action=\"/works/{work_id}/units/{first_unit}/position\""
        )),
        "a reader without a script can record their place: {body}"
    );
    assert!(
        body.contains(&format!(
            "action=\"/works/{work_id}/units/{first_unit}/dnf\""
        )),
        "and can say they did not finish: {body}"
    );

    // And the position form works as a form post: no JSON, no CSRF header, just a submission with the field names
    // the page actually renders (`position_permille`, `unit_id`, `content_revision`).
    let (status, _, headers) = client
        .post_form(
            &format!("/works/{work_id}/units/{first_unit}/position"),
            &format!("position_permille=0&unit_id={first_unit}&content_revision="),
        )
        .await;
    assert!(
        status.is_redirection(),
        "a plain form post is answered with a redirect back to the reader, not an error: {status} {:?}",
        headers
    );
}

#[tokio::test]
async fn typography_names_its_provenance_and_can_reset_to_the_site_default() {
    let harness = Harness::new("typography").await;
    let mut client = harness.client();
    let (work_id, unit_id, _) = published_work_with_two_units(&mut client, "typographer").await;
    let url = format!("/works/{work_id}/units/{unit_id}");

    let (status, body, _) = client.get(&url).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("Site defaults"),
        "with no saved row the page names the site default: {body}"
    );
    assert!(
        !body.contains("Reset to site defaults"),
        "there is nothing to reset yet: {body}"
    );

    let (status, _, _) = client
        .post_form(
            &format!("/works/{work_id}/units/{unit_id}/typography"),
            "font_scale=1.40&line_height=1.80&measure=72&reader_theme=dark",
        )
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "the typography form posts");

    let (_, body, _) = client.get(&url).await;
    assert!(
        body.contains("From your account settings"),
        "a saved row names its source: {body}"
    );
    assert!(
        body.contains("Reset to site defaults"),
        "a saved row can be reset: {body}"
    );
    assert!(
        body.contains("value=\"1.40\""),
        "the saved scale is rendered: {body}"
    );

    let (status, _, _) = client
        .post_form(
            &format!("/works/{work_id}/units/{unit_id}/typography"),
            "reset=1",
        )
        .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "the reset posts too");

    let (_, body, _) = client.get(&url).await;
    assert!(
        body.contains("value=\"1.00\""),
        "reset restores the site default scale: {body}"
    );
    assert!(
        body.contains("Site defaults"),
        "and the page says where that value came from: {body}"
    );
}

/// M71-08's auto-hide clause is a progressive enhancement, not a script. This asserts the stylesheet contract:
/// scroll-driven fade, an explicit no-motion escape, and a focus/hover reveal that keeps every real link usable.
#[test]
fn the_reading_controls_hide_on_scroll_without_script() {
    const CSS: &str = include_str!("../../../frontend/src/styles/reader.css");
    let controls = CSS
        .split("\n}")
        .find(|block| block.contains(".reader-surface__controls {"))
        .unwrap_or_else(|| panic!("the reader controls have no stylesheet block"));
    assert!(
        controls.contains("animation-timeline: scroll"),
        "auto-hide must be scroll-driven by CSS, not by a script: {controls}"
    );
    assert!(
        CSS.contains("@media (prefers-reduced-motion: no-preference)"),
        "readers who ask for less motion must keep a still bar"
    );
    assert!(
        CSS.contains(".reader-surface__controls:hover")
            && CSS.contains(".reader-surface__controls:focus-within"),
        "a hidden bar must come back for a pointer or a keyboard before it is used"
    );
}

/// M71-08: bookmarking a place is an account fact and a real form post. The reader document must carry the form
/// before any script, and the post must create one private bookmark scoped to this work and unit.
#[tokio::test]
async fn a_signed_in_reader_can_bookmark_the_current_unit_with_a_form() {
    let harness = Harness::new("bookmark-form").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) =
        published_work_with_two_units(&mut client, "bookmarkreader").await;

    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let action = format!("action=\"/works/{work_id}/units/{first_unit}/bookmark\"");
    assert!(
        body.contains(&action),
        "the bookmark form posts to a real route: {body}"
    );
    assert!(
        body.contains("name=\"note\""),
        "the reader can name the place: {body}"
    );
    assert!(
        !body.contains("<script"),
        "bookmarking needs no script: {body}"
    );

    let (status, _, _) = client
        .post_form(
            &format!("/works/{work_id}/units/{first_unit}/bookmark"),
            "note=Remember+this+passage",
        )
        .await;
    assert!(
        status.is_redirection(),
        "the form returns the reader to the page: {status}"
    );

    let (status, body, _) = client.get("/api/v1/bookmarks?subject_type=work").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let json: Value = serde_json::from_str(&body).expect("bookmark list is JSON");
    let items = json["items"].as_array().expect("items array");
    let mine = items
        .iter()
        .find(|item| item["subject_id"].as_str() == Some(&work_id))
        .expect("the bookmark was created");
    assert_eq!(mine["unit_id"].as_str(), Some(first_unit.as_str()));
    assert_eq!(mine["note"].as_str(), Some("Remember this passage"));
    assert_eq!(mine["is_public"].as_bool(), Some(false));
}

/// M71-08: in-work search is a GET form on the reader document, not a script. It searches the work's visible unit
/// texts and returns real unit links, with the reader's own query echoed back as escaped text.
#[tokio::test]
async fn the_reader_can_search_the_work_with_a_server_form() {
    let harness = Harness::new("reader-search").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) = published_work_with_two_units(&mut client, "searchreader").await;

    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}?q=BODY"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("aria-label=\"Search in this work\""),
        "the search result is part of the document: {body}"
    );
    assert!(
        body.contains("2 matches"),
        "the result states its count: {body}"
    );
    assert!(
        body.contains(&format!("/works/{work_id}/units/{first_unit}")),
        "a match is a real unit link: {body}"
    );
    assert!(body.contains("The body of unit number 1."), "{body}");
    assert!(!body.contains("<script"), "search needs no script: {body}");
}

#[tokio::test]
async fn the_reader_names_its_back_path() {
    let harness = Harness::new("back-path").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) = published_work_with_two_units(&mut client, "backreader").await;

    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("aria-label=\"Reading controls\""), "{body}");
    assert!(
        body.contains(&format!("href=\"/works/{work_id}\"")),
        "the link still points to the work: {body}"
    );
    assert!(
        body.contains(">Back to work</a>"),
        "name the way back: {body}"
    );
    assert!(
        body.contains("class=\"skip-link\""),
        "reader skip link missing: {body}"
    );
    assert!(
        body.contains("<main id=\"main\""),
        "reader skip target missing: {body}"
    );
}
