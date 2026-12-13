//! M75-02: the review door, and the two different suggestion shapes.
//!
//! A character/relationship proposal lives in `ai_entity_proposals` until
//! [`accept_entity_proposal`] is called; a tag suggestion can live in
//! `work_tags` with `status='suggested'` because that table already has the
//! provenance columns. Both tests assert the authoritative row does not exist
//! before the review call.

use darkhold_db::entity_proposals::{
    accept_entity_proposal, accept_tag, get, insert_suggestions, list_for_work,
    reject_entity_proposal, reject_tag, suggest_tag, work_text, ProposalInput,
};
use darkhold_db::{taxonomy, Database};

fn scratch_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "darkhold-proposal-review-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

async fn database(tag: &str) -> (Database, std::path::PathBuf) {
    let dir = scratch_dir(tag);
    let db = match std::env::var("DARKHOLD_TEST_PG_URL") {
        Ok(admin_url) if !admin_url.is_empty() => {
            static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let name = format!(
                "lh_test_review_{}_{}",
                std::process::id(),
                COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            );
            test_support::empty_postgres(&admin_url, &name)
                .await
                .expect("an empty PostgreSQL database")
        }
        _ => {
            let config = darkhold_db::DatabaseConfig::new(format!(
                "sqlite://{}/darkhold.sqlite?mode=rwc",
                dir.display()
            ));
            Database::connect(&config).await.expect("connect")
        }
    };
    db.migrate().await.expect("migrate");
    (db, dir)
}

async fn execute(db: &Database, statement: &str) -> Result<(), sqlx::Error> {
    match db.backend() {
        darkhold_db::Backend::Sqlite => sqlx::query(statement)
            .execute(db.sqlite_pool().expect("sqlite"))
            .await
            .map(|_| ()),
        darkhold_db::Backend::Postgres => sqlx::query(statement)
            .execute(db.postgres_pool().expect("postgres"))
            .await
            .map(|_| ()),
    }
}

async fn fixture(db: &Database) -> (String, String) {
    let account = uuid::Uuid::new_v4().to_string();
    let pseud = uuid::Uuid::new_v4().to_string();
    let work = uuid::Uuid::new_v4().to_string();
    execute(
        db,
        &format!(
            "INSERT INTO accounts (id, email, created_at, updated_at) \
             VALUES ('{account}', 'review-{account}@x.test', \
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
    .expect("account");
    execute(
        db,
        &format!(
            "INSERT INTO pseuds (id, account_id, handle, display_name, created_at, updated_at) \
             VALUES ('{pseud}', '{account}', 'review{pseud}', 'Review', \
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
    .expect("pseud");
    execute(
        db,
        &format!(
            "INSERT INTO works (id, owner_pseud_id, title, created_at, updated_at) \
             VALUES ('{work}', '{pseud}', 'Reviewed', \
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
    .expect("work");
    (account, work)
}

fn proposal(work: &str, kind: &str, subject: &str) -> ProposalInput {
    ProposalInput {
        work_id: work.to_owned(),
        kind: kind.to_owned(),
        subject_name: subject.to_owned(),
        object_name: None,
        rel_type: None,
        prominence: "protagonist".to_owned(),
        is_pov: true,
        confidence: 0.9,
        support_chunks: 3,
        evidence_json: "[]".to_owned(),
        model: "mock".to_owned(),
        prompt_version: "m75-02.v1".to_owned(),
    }
}

#[tokio::test]
async fn character_is_not_authoritative_until_accepted() {
    let (db, dir) = database("character").await;
    let (account, work) = fixture(&db).await;
    insert_suggestions(&db, &[proposal(&work, "character", "Harry Potter")])
        .await
        .expect("insert");
    let suggested = list_for_work(&db, &work, Some("suggested"))
        .await
        .expect("list");
    assert_eq!(suggested.len(), 1);
    let before: i64 = match db.backend() {
        darkhold_db::Backend::Sqlite => sqlx::query_scalar("SELECT count(*) FROM work_characters")
            .fetch_one(db.sqlite_pool().expect("sqlite"))
            .await
            .expect("count"),
        darkhold_db::Backend::Postgres => {
            sqlx::query_scalar("SELECT count(*) FROM work_characters")
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("count")
        }
    };
    assert_eq!(before, 0, "extraction must not write work_characters");

    let accepted = accept_entity_proposal(&db, &suggested[0].id, &account)
        .await
        .expect("accept");
    assert_eq!(accepted.state, "accepted");

    let (prominence, is_pov): (String, i64) = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_as("SELECT prominence, is_pov FROM work_characters")
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("row")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_as("SELECT prominence, is_pov::bigint FROM work_characters")
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("row")
        }
    };
    assert_eq!(prominence, "protagonist");
    assert_eq!(is_pov, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn accepted_character_stays_out_of_the_suggested_list() {
    let (db, dir) = database("states").await;
    let (account, work) = fixture(&db).await;
    insert_suggestions(&db, &[proposal(&work, "character", "Hermione Granger")])
        .await
        .expect("insert");
    let suggested = list_for_work(&db, &work, Some("suggested"))
        .await
        .expect("list");
    let id = suggested[0].id.clone();
    accept_entity_proposal(&db, &id, &account)
        .await
        .expect("accept");
    assert!(list_for_work(&db, &work, Some("suggested"))
        .await
        .expect("list")
        .is_empty());
    assert_eq!(
        get(&db, &id).await.expect("get").expect("row").state,
        "accepted"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn rejected_and_accepted_are_not_reversible_by_the_other_door() {
    let (db, dir) = database("reject").await;
    let (account, work) = fixture(&db).await;
    insert_suggestions(&db, &[proposal(&work, "character", "Ron Weasley")])
        .await
        .expect("insert");
    let id = list_for_work(&db, &work, None).await.expect("list")[0]
        .id
        .clone();
    let rejected = reject_entity_proposal(&db, &id, &account)
        .await
        .expect("reject");
    assert_eq!(rejected.state, "rejected");
    assert!(accept_entity_proposal(&db, &id, &account).await.is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn relationship_is_written_only_by_acceptance() {
    let (db, dir) = database("relationship").await;
    let (account, work) = fixture(&db).await;
    let mut proposal = proposal(&work, "relationship", "Harry Potter");
    proposal.object_name = Some("Ginny Weasley".to_owned());
    proposal.rel_type = Some("romantic".to_owned());
    proposal.prominence = "secondary".to_owned();
    proposal.is_pov = false;
    insert_suggestions(&db, &[proposal]).await.expect("insert");

    let before: i64 = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_scalar("SELECT count(*) FROM work_relationships")
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("count")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_scalar("SELECT count(*) FROM work_relationships")
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("count")
        }
    };
    assert_eq!(before, 0, "extraction must not write work_relationships");

    let suggested = list_for_work(&db, &work, Some("suggested"))
        .await
        .expect("list");
    assert_eq!(suggested.len(), 1);
    accept_entity_proposal(&db, &suggested[0].id, &account)
        .await
        .expect("accept");
    let (rel_type, prominence): (String, String) = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_as("SELECT rel_type, prominence FROM work_relationships")
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("row")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_as("SELECT rel_type, prominence FROM work_relationships")
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("row")
        }
    };
    assert_eq!(rel_type, "romantic");
    assert_eq!(prominence, "secondary");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn tag_suggestion_is_suggested_until_accepted_and_never_author_sourced() {
    let (db, dir) = database("tag").await;
    let (_account, work) = fixture(&db).await;
    let node = taxonomy::create_node(&db, "tag", "Time Travel")
        .await
        .expect("node");
    assert!(suggest_tag(&db, &work, &node.id, "primary", 0.8, 3)
        .await
        .expect("suggest"));
    let (source, status): (String, String) = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_as("SELECT source, status FROM work_tags WHERE work_id = ?")
                .bind(&work)
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("row")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_as("SELECT source, status FROM work_tags WHERE work_id = ?::uuid")
                .bind(&work)
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("row")
        }
    };
    assert_eq!(source, "inferred");
    assert_eq!(status, "suggested");
    assert!(accept_tag(&db, &work, &node.id).await.expect("accept"));
    let status: String = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_scalar("SELECT status FROM work_tags WHERE work_id = ?")
                .bind(&work)
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("status")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_scalar("SELECT status FROM work_tags WHERE work_id = ?::uuid")
                .bind(&work)
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("status")
        }
    };
    assert_eq!(status, "applied");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn rejecting_a_tag_leaves_a_rejected_row_not_a_deleted_one() {
    let (db, dir) = database("tag-reject").await;
    let (_account, work) = fixture(&db).await;
    let node = taxonomy::create_node(&db, "tag", "Angst")
        .await
        .expect("node");
    suggest_tag(&db, &work, &node.id, "secondary", 0.7, 2)
        .await
        .expect("suggest");
    assert!(reject_tag(&db, &work, &node.id).await.expect("reject"));
    let status: String = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_scalar("SELECT status FROM work_tags WHERE work_id = ?")
                .bind(&work)
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("status")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_scalar("SELECT status FROM work_tags WHERE work_id = ?::uuid")
                .bind(&work)
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("status")
        }
    };
    assert_eq!(status, "rejected");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn work_text_is_every_live_units_current_revision_in_order() {
    let (db, dir) = database("work_text").await;
    let (_, work) = fixture(&db).await;
    let pseud: String = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_scalar("SELECT owner_pseud_id FROM works WHERE id = ?")
                .bind(&work)
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("pseud")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_scalar("SELECT owner_pseud_id::text FROM works WHERE id = ::uuid")
                .bind(&work)
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("pseud")
        }
    };
    for (order, label) in [(10_i64, "First"), (20_i64, "Second")] {
        let revision = uuid::Uuid::new_v4().to_string();
        let unit = uuid::Uuid::new_v4().to_string();
        execute(
            &db,
            &format!(
                "INSERT INTO units (id, work_id, order_key, title, created_at, updated_at, version) VALUES ('{unit}', '{work}', {order}, '{label}', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 1)"
            ),
        )
        .await
        .expect("unit");
        execute(
            &db,
            &format!(
                "INSERT INTO revisions (id, unit_id, revision_number, document_json, sanitized_html, plain_text, word_count, created_by_pseud_id, created_at) VALUES ('{revision}', '{unit}', 1, '{{}}', '<p>{label}</p>', '{label} body', 2, '{pseud}', '2026-01-01T00:00:00Z')"
            ),
        )
        .await
        .expect("revision");
        execute(
            &db,
            &format!("UPDATE units SET current_revision_id = '{revision}' WHERE id = '{unit}'"),
        )
        .await
        .expect("point at revision");
    }

    let text = work_text(&db, &work).await.expect("work text");
    assert_eq!(text, "First body\n\nSecond body");
    let _ = std::fs::remove_dir_all(dir);
}
