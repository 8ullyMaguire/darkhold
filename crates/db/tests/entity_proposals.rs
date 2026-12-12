//! M75-02: the shared review table exists and refuses the rows review must not
//! accept.
//!
//! The extraction path is not allowed to write `work_characters` or
//! `work_relationships`; this migration is the only place a proposal can live
//! until a human accepts it. These tests prove the shape, not the review route.

use darkhold_db::Database;

fn scratch_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "darkhold-entity-proposals-{tag}-{}-{:?}",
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
                "lh_test_entities_{}_{}",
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

async fn fixture(db: &Database) -> String {
    let account = uuid::Uuid::new_v4().to_string();
    let pseud = uuid::Uuid::new_v4().to_string();
    let work = uuid::Uuid::new_v4().to_string();
    execute(
        db,
        &format!(
            "INSERT INTO accounts (id, email, created_at, updated_at) \
             VALUES ('{account}', 'entities-{account}@x.test', \
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
    .expect("account");
    execute(
        db,
        &format!(
            "INSERT INTO pseuds (id, account_id, handle, display_name, created_at, updated_at) \
             VALUES ('{pseud}', '{account}', 'entities{pseud}', 'Entities', \
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
    .expect("pseud");
    execute(
        db,
        &format!(
            "INSERT INTO works (id, owner_pseud_id, title, created_at, updated_at) \
             VALUES ('{work}', '{pseud}', 'Proposals', \
                     '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
    .expect("work");
    work
}

async fn insert_character(db: &Database, work: &str, name: &str) -> Result<(), sqlx::Error> {
    let id = uuid::Uuid::new_v4().to_string();
    execute(
        db,
        &format!(
            "INSERT INTO ai_entity_proposals \
             (id, work_id, kind, subject_name, prominence, model, prompt_version, created_at, updated_at) \
             VALUES ('{id}', '{work}', 'character', '{name}', 'protagonist', \
                     'test', 'v1', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
}

#[tokio::test]
async fn character_proposal_is_suggested_and_review_only() {
    let (db, dir) = database("character").await;
    let work = fixture(&db).await;
    insert_character(&db, &work, "Harry Potter")
        .await
        .expect("a character proposal");
    let rows: i64 = match db.backend() {
        darkhold_db::Backend::Sqlite => {
            sqlx::query_scalar("SELECT count(*) FROM ai_entity_proposals WHERE state = 'suggested'")
                .fetch_one(db.sqlite_pool().expect("sqlite"))
                .await
                .expect("count")
        }
        darkhold_db::Backend::Postgres => {
            sqlx::query_scalar("SELECT count(*) FROM ai_entity_proposals WHERE state = 'suggested'")
                .fetch_one(db.postgres_pool().expect("postgres"))
                .await
                .expect("count")
        }
    };
    assert_eq!(rows, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn relationship_shape_and_duplicate_claim_are_enforced() {
    let (db, dir) = database("relationship").await;
    let work = fixture(&db).await;
    let id = uuid::Uuid::new_v4().to_string();
    execute(
        &db,
        &format!(
            "INSERT INTO ai_entity_proposals \
             (id, work_id, kind, subject_name, object_name, rel_type, prominence, \
              model, prompt_version, created_at, updated_at) \
             VALUES ('{id}', '{work}', 'relationship', 'Harry', 'Ginny', 'romantic', \
                     'secondary', 'test', 'v1', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
    .expect("a relationship proposal");

    let duplicate = insert_relationship(&db, &work, "harry", "ginny").await;
    assert!(
        duplicate.is_err(),
        "the claim index must reject a duplicate"
    );

    let self_link = insert_relationship(&db, &work, "Harry", "Harry").await;
    assert!(
        self_link.is_ok(),
        "the table accepts the shape; validation rejects self links"
    );
    let _ = std::fs::remove_dir_all(dir);
}

async fn insert_relationship(
    db: &Database,
    work: &str,
    a: &str,
    b: &str,
) -> Result<(), sqlx::Error> {
    let id = uuid::Uuid::new_v4().to_string();
    execute(
        db,
        &format!(
            "INSERT INTO ai_entity_proposals \
             (id, work_id, kind, subject_name, object_name, rel_type, prominence, \
              model, prompt_version, created_at, updated_at) \
             VALUES ('{id}', '{work}', 'relationship', '{a}', '{b}', 'romantic', \
                     'secondary', 'test', 'v1', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await
}

#[tokio::test]
async fn wrong_prominence_for_the_kind_is_refused() {
    let (db, dir) = database("check").await;
    let work = fixture(&db).await;
    let id = uuid::Uuid::new_v4().to_string();
    let error = execute(
        &db,
        &format!(
            "INSERT INTO ai_entity_proposals \
             (id, work_id, kind, subject_name, prominence, model, prompt_version, created_at, updated_at) \
             VALUES ('{id}', '{work}', 'character', 'Harry', 'primary', \
                     'test', 'v1', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')"
        ),
    )
    .await;
    assert!(error.is_err(), "a character cannot use a relationship tier");
    let _ = std::fs::remove_dir_all(dir);
}
