//! `[works] anonymous_metadata_public` — a guest opens the record, the text stays locked.
//!
//! The owner's rule is *anonymous visitors browse, they do not read*. On a private instance the
//! reading decision answers an anonymous caller `AnonymousReadingDisabled`, which the work page
//! renders as the 404 document — so a work linked from the anonymous search results lands on
//! "not found". The switch turns that one denial into `MetadataOnly` for eligible records
//! (published, public or unlisted, rating at or below the anonymous ceiling), and every test here
//! asserts **both halves**: the record is served, and the text is not.
//!
//! The negative half is the point. A test that only asserts `200` and a title passes against a
//! page that also linked the chapter; the sentinel string and the zero `/units/` count are what
//! fail when the lock leaks.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use darkhold_app::config::{Config, InstanceMode};
use darkhold_app::server::{self, set_trust_proxy};
use darkhold_app::state::AppState;
use darkhold_db::DatabaseConfig;
use std::path::{Path, PathBuf};
use tower::ServiceExt;

const SENTINEL: &str = "SECRET-BODY-SENTINEL";

fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "darkhold-guestdetail-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn config_for(dir: &Path, anonymous_metadata_public: bool) -> Config {
    let mut config = Config::development_defaults();
    config.storage.root = dir.to_path_buf();
    config.database = DatabaseConfig::new(format!(
        "sqlite://{}/darkhold.sqlite?mode=rwc",
        dir.display()
    ));
    // The live instance's posture: a private instance with anonymous search already open.
    config.instance.mode = InstanceMode::Private;
    config.search.anonymous = true;
    config.works.anonymous_metadata_public = anonymous_metadata_public;
    config
}

const PUBLIC_WORK: &str = "01957000-0000-4000-8000-0000000000a1";
const UNLISTED_WORK: &str = "01957000-0000-4000-8000-0000000000a2";
const PRIVATE_WORK: &str = "01957000-0000-4000-8000-0000000000a3";
const RESTRICTED_WORK: &str = "01957000-0000-4000-8000-0000000000a4";
const DRAFT_WORK: &str = "01957000-0000-4000-8000-0000000000a5";
const EXPLICIT_WORK: &str = "01957000-0000-4000-8000-0000000000a6";
const UNIT_ONE: &str = "01956000-0000-4000-8000-0000000000b1";
const UNIT_TWO: &str = "01956000-0000-4000-8000-0000000000b2";
const REVISION_ONE: &str = "01956000-0000-4000-8000-0000000000c1";
const REVISION_TWO: &str = "01956000-0000-4000-8000-0000000000c2";
const PSEUD: &str = "01955000-0000-4000-8000-0000000000d1";
const ACCOUNT: &str = "01955000-0000-4000-8000-0000000000e1";
const TAG_NODE: &str = "01954000-0000-4000-8000-0000000000f1";

struct Harness {
    _dir: PathBuf,
    tdb: test_support::TestDb,
    config: Config,
}

impl Harness {
    async fn new(tag: &str, anonymous_metadata_public: bool) -> Self {
        set_trust_proxy(false);
        let dir = scratch_dir(tag);
        let tdb = test_support::TestDb::connect_with_dir(tag, &dir).await;
        let config = config_for(&dir, anonymous_metadata_public);
        Self {
            _dir: dir,
            tdb,
            config,
        }
    }

    fn router(&self) -> axum::Router {
        server::build_router(AppState::new(self.config.clone(), self.tdb.db().clone()))
    }

    fn client(&self) -> Client {
        Client::new(self.router())
    }

    async fn exec(&self, statement: &str) {
        test_support::exec_one(self.tdb.db(), statement).await;
    }

    async fn work(&self, id: &str, title: &str, visibility: &str, rating: &str, lifecycle: &str) {
        self.exec(&format!(
            "INSERT INTO works (id, owner_pseud_id, title, summary, language, rating, visibility,
                                lifecycle, completion, published_at, created_at, updated_at, version)
             VALUES ('{id}','{PSEUD}',{title},'A blurb about the thing.','en','{rating}','{visibility}',
                     '{lifecycle}','in_progress','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',
                     '2026-01-01T00:00:00Z',1)"
        ))
        .await;
        self.exec(&format!(
            "INSERT INTO publication_events (id, work_id, action, occurred_at, actor_pseud_id)
             VALUES (lower(hex(randomblob(16))),'{id}','publish','2026-01-01T00:00:00Z','{PSEUD}')"
        ))
        .await;
        self.exec(&format!(
            "INSERT INTO work_contributors (work_id, pseud_id, role, public_attribution, created_at)
             VALUES ('{id}','{PSEUD}','owner',1,'2026-01-01T00:00:00Z')"
        ))
        .await;
    }

    async fn seed(&self) {
        self.exec(&format!(
            "INSERT INTO accounts (id, status, email, age_state, created_at, updated_at, version)
             VALUES ('{ACCOUNT}','active','guestdetail@example.invalid','adult',
                     '2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',1)"
        ))
        .await;
        self.exec(&format!(
            "INSERT INTO pseuds (id, account_id, handle, display_name, discoverability, created_at,
                                 updated_at, version)
             VALUES ('{PSEUD}','{ACCOUNT}','hollowgast','Hollow Gast','listed',
                     '2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',1)"
        ))
        .await;

        self.work(
            PUBLIC_WORK,
            "'The Long Way Round'",
            "public",
            "general",
            "published",
        )
        .await;
        self.work(
            UNLISTED_WORK,
            "'An Unlisted Thing'",
            "unlisted",
            "teen",
            "published",
        )
        .await;
        self.work(
            PRIVATE_WORK,
            "'A Private Thing'",
            "private",
            "general",
            "published",
        )
        .await;
        self.work(
            RESTRICTED_WORK,
            "'A Restricted Thing'",
            "restricted",
            "general",
            "published",
        )
        .await;
        self.work(DRAFT_WORK, "'A Draft Thing'", "public", "general", "draft")
            .await;
        self.work(
            EXPLICIT_WORK,
            "'An Explicit Thing'",
            "public",
            "explicit",
            "published",
        )
        .await;

        for (unit, revision, order, title, words) in [
            (UNIT_ONE, REVISION_ONE, 10, "One", 1200),
            (UNIT_TWO, REVISION_TWO, 20, "Two", 800),
        ] {
            self.exec(&format!(
                "INSERT INTO units (id, work_id, order_key, title, current_revision_id, created_at,
                                    updated_at, version)
                 VALUES ('{unit}','{PUBLIC_WORK}',{order},'{title}',NULL,
                         '2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',1)"
            ))
            .await;
            self.exec(&format!(
                "INSERT INTO revisions (id, unit_id, revision_number, document_json, sanitized_html,
                                        plain_text, word_count, created_by_pseud_id, created_at)
                 VALUES ('{revision}','{unit}',1,'{{}}','<p>{SENTINEL}</p>','{SENTINEL}',{words},'{PSEUD}',
                         '2026-01-01T00:00:00Z')"
            ))
            .await;
            self.exec(&format!(
                "UPDATE units SET current_revision_id = '{revision}' WHERE id = '{unit}'"
            ))
            .await;
        }

        self.exec(&format!(
            "INSERT INTO canonical_entities (id, kind, canonical, norm, created_at)
             VALUES ('{TAG_NODE}','tag','slow burn','slow burn','2026-01-01T00:00:00Z')"
        ))
        .await;
        self.exec(&format!(
            "INSERT INTO work_tags (work_id, node_id, prominence, added_at)
             VALUES ('{PUBLIC_WORK}','{TAG_NODE}',1,'2026-01-01T00:00:00Z')"
        ))
        .await;
    }
}

struct Client {
    app: axum::Router,
}

impl Client {
    fn new(app: axum::Router) -> Self {
        Self { app }
    }

    async fn get(&mut self, uri: &str) -> (StatusCode, String) {
        let response = self
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(uri)
                    .header(header::ACCEPT, "text/html")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8_lossy(&body).into_owned())
    }
}

#[tokio::test]
async fn a_private_instance_hides_the_record_until_the_switch_is_on() {
    let harness = Harness::new("guest-off", false).await;
    harness.seed().await;
    let mut client = harness.client();

    let (status, body) = client.get(&format!("/works/{PUBLIC_WORK}")).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "the default stays absent: {body}"
    );

    let (status, body) = client.get(&format!("/api/v1/works/{PUBLIC_WORK}")).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "the record door stays refused: {body}"
    );
}

#[tokio::test]
async fn the_record_opens_and_the_text_stays_locked() {
    let harness = Harness::new("guest-on", true).await;
    harness.seed().await;
    let mut client = harness.client();

    let (status, body) = client.get(&format!("/works/{PUBLIC_WORK}")).await;
    assert_eq!(status, StatusCode::OK, "the record is a document: {body}");
    assert!(body.contains("The Long Way Round"), "{body}");
    assert!(
        body.contains("Hollow Gast") && body.contains("/people/hollowgast"),
        "the byline is the record: {body}"
    );
    assert!(body.contains("A blurb about the thing."), "{body}");
    assert!(
        body.contains("slow burn"),
        "tags are part of the record: {body}"
    );
    assert!(
        body.contains("2,000 words"),
        "the length line is part of the record: {body}"
    );
    assert!(
        body.contains("One") && body.contains("Two"),
        "chapter titles are named: {body}"
    );
    assert!(
        body.contains("/sign-in"),
        "the lock sentence offers the sign-in page: {body}"
    );
    assert!(
        body.contains("text is held"),
        "the page says plainly why no chapter opens: {body}"
    );
    // The negative half: the body never reaches a guest, and no link points at a chapter.
    assert!(
        !body.contains(SENTINEL),
        "the chapter body must not appear in the document: {body}"
    );
    assert_eq!(
        body.matches("/units/").count(),
        0,
        "a locked record links no unit it cannot open: {body}"
    );
    assert!(
        !body.contains("Start reading"),
        "there is no reading action on a locked record: {body}"
    );

    // The JSON record carries the record and says the text is withheld.
    let (status, json) = client.get(&format!("/api/v1/works/{PUBLIC_WORK}")).await;
    assert_eq!(status, StatusCode::OK, "the API record door: {json}");
    assert!(!json.contains(SENTINEL), "no body text in the JSON: {json}");
    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON record");
    assert_eq!(value["title"], "The Long Way Round", "{json}");
    assert_eq!(value["content_withheld"], true, "{json}");
    assert!(
        value["units"]
            .as_array()
            .is_some_and(|units| !units.is_empty()),
        "the record carries its unit list: {json}"
    );

    // An unlisted work is reachable by the direct link, as it is for a reader.
    let (status, body) = client.get(&format!("/works/{UNLISTED_WORK}")).await;
    assert_eq!(status, StatusCode::OK, "unlisted opens by link: {body}");
    assert!(body.contains("An Unlisted Thing"), "{body}");
}

#[tokio::test]
async fn every_text_door_still_refuses() {
    let harness = Harness::new("guest-text", true).await;
    harness.seed().await;
    let mut client = harness.client();

    let (status, body) = client
        .get(&format!("/api/v1/works/{PUBLIC_WORK}/chapters/{UNIT_ONE}"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "unit read refuses: {body}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&body).unwrap()["error"]["code"],
        "CONTENT_RESTRICTED",
        "the unit door refuses for the same reason the work door did: {body}"
    );
    assert!(
        !body.contains(SENTINEL),
        "the unit door carries no text: {body}"
    );

    let (status, body) = client
        .get(&format!("/api/v1/chapters/{UNIT_ONE}/revisions"))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "revisions refuse: {body}");

    let (status, body) = client
        .get(&format!("/works/{PUBLIC_WORK}/units/{UNIT_ONE}"))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "reader page refuses: {body}");
    assert!(
        !body.contains(SENTINEL),
        "the reader page carries no text: {body}"
    );
}

#[tokio::test]
async fn ineligible_works_stay_hidden_or_refused() {
    let harness = Harness::new("guest-ineligible", true).await;
    harness.seed().await;
    let mut client = harness.client();

    for work in [DRAFT_WORK, PRIVATE_WORK, RESTRICTED_WORK] {
        let (status, body) = client.get(&format!("/works/{work}")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{work} stays absent: {body}");
    }

    // Above the anonymous ceiling: the rating refusal is not turned into a record.
    let (status, body) = client.get(&format!("/works/{EXPLICIT_WORK}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "explicit stays 404: {body}");
    let (status, body) = client.get(&format!("/api/v1/works/{EXPLICIT_WORK}")).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "explicit record refused: {body}"
    );

    // A draft does not exist for anyone but its author.
    let (status, _) = client.get(&format!("/api/v1/works/{DRAFT_WORK}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "draft is absent in the API");
}

#[tokio::test]
async fn a_signed_in_reader_gets_the_record_without_the_withheld_flag() {
    let harness = Harness::new("guest-signed-in", true).await;
    harness.seed().await;
    let mut reader = test_support::TestClient::new(harness.router());
    test_support::register(&mut reader, "guest-reader@test.dev", "guest_reader").await;

    let (status, body) = reader.get(format!("/api/v1/works/{PUBLIC_WORK}")).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a signed-in reader reads the record: {body}"
    );
    assert!(
        body.get("content_withheld").is_none(),
        "the withheld flag is for the locked reading only: {body}"
    );
}
