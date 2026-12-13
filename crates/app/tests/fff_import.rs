//! FFF import writes bodies, units and a library link through the real store.
//!
//! The bundle is a fixture so this test does not depend on a live source. It
//! still exercises `import_one` end to end: library item, work, revisions,
//! tags and publication.

use darkhold_app::config::Config;
use darkhold_app::fff::{import_one, FffBundle, FffChapter, FffTarget};
use darkhold_app::server;
use darkhold_app::state::AppState;
use std::str::FromStr;
use test_support::{scratch_dir, sign_in_as, TestClient, TestDb};

#[tokio::test]
async fn a_bundle_becomes_a_work_with_bodies_and_tags() {
    let dir = scratch_dir("fff_import");
    let tdb = TestDb::connect_with_dir("fff_import", &dir).await;
    let mut config = Config::development_defaults();
    config.storage.root = dir;
    let mut owner = TestClient::new(server::build_router(AppState::new(
        config.clone(),
        tdb.db().clone(),
    )));
    let account = sign_in_as(&mut owner, &tdb, "fff-import@example.com", "fffimport").await;
    let pseud: String = sqlx::query_scalar("SELECT id FROM pseuds WHERE account_id = ?")
        .bind(&account)
        .fetch_one(tdb.db().sqlite_pool().expect("sqlite handle"))
        .await
        .expect("owner pseud");

    let bundle = FffBundle {
        source_url: "https://example.test/works/42".to_owned(),
        story_id: "42".to_owned(),
        title: "The Fixture".to_owned(),
        author: "A Writer".to_owned(),
        author_url: None,
        summary: "A summary".to_owned(),
        language: "en".to_owned(),
        word_count: Some(12),
        status: "complete".to_owned(),
        rating: "Teen".to_owned(),
        warnings: vec![],
        tags: vec!["Adventure".to_owned(), "adventure".to_owned()],
        characters: vec![],
        relationships: vec![],
        published_at: None,
        updated_at: None,
        chapters: vec![
            FffChapter {
                title: "One".to_owned(),
                html: "<p>First body words.</p>".to_owned(),
            },
            FffChapter {
                title: "Two".to_owned(),
                html: "<p>Second body words.</p>".to_owned(),
            },
        ],
    };
    let target = FffTarget {
        library_item_id: String::new(),
        account_id: account.clone(),
        source_key: "ao3".to_owned(),
        source_work_key: "42".to_owned(),
        source_url: bundle.source_url.clone(),
        work_id: None,
    };
    let pseud = darkhold_domain::PseudId::from_str(&pseud).expect("pseud id");
    let report = import_one(tdb.db(), &config, &target, &bundle, pseud, false)
        .await
        .expect("import");
    assert_eq!(report.units, 2);
    assert_eq!(report.tags, 1);

    let work_id: String =
        sqlx::query_scalar("SELECT work_id FROM library_items WHERE source_work_key = ?")
            .bind("42")
            .fetch_one(tdb.db().sqlite_pool().expect("sqlite handle"))
            .await
            .expect("linked library item");
    assert_eq!(work_id, report.work_id);

    let units: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM units WHERE work_id = ?")
        .bind(&work_id)
        .fetch_one(tdb.db().sqlite_pool().expect("sqlite handle"))
        .await
        .expect("unit count");
    assert_eq!(units, 2);

    let bodies: Vec<String> =
        sqlx::query_scalar("SELECT plain_text FROM revisions WHERE unit_id IN (SELECT id FROM units WHERE work_id = ?)")
            .bind(&work_id)
            .fetch_all(tdb.db().sqlite_pool().expect("sqlite handle"))
            .await
            .expect("revision bodies");
    assert!(bodies.iter().any(|body| body.contains("First body")));
    assert!(bodies.iter().any(|body| body.contains("Second body")));

    tdb.cleanup().await;
}
