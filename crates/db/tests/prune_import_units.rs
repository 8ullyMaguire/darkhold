//! The re-import leak: superseded imports are pruned, and only those.
//!
//! # What this asserts
//!
//! `import_units` grew without bound because every re-import of a library item
//! wrote a fresh set of unit rows and nothing ever deleted them. Measured on the
//! live instance before `prune_superseded_import_units` existed: 20,471
//! completed import jobs covered 208 library items — about 98 re-imports each —
//! and 99.6% of a 27.9M-row table belonged to imports a newer one had already
//! replaced.
//!
//! The prune must therefore be exactly as narrow as the readers need:
//!
//! 1. **The newest import per item survives.** `previous_units_for` selects it
//!    with `ORDER BY created_at DESC LIMIT 1`; losing its rows would break
//!    resume — the one thing these rows are for.
//! 2. **Superseded imports go**, units and all (the rows cascade from
//!    `import_jobs`).
//! 3. **A live import is never touched**, however old it is. `queued`,
//!    `running` and `paused` are somebody's pending work, the same rule
//!    `purge_terminal_jobs` follows for the queue.
//! 4. **A recent terminal import is never touched** — the window is real, so a
//!    prune run cannot eat an import a person is still looking at.
//!
//! Each assertion is written so that deleting the guard makes it fail; a test
//! that passes on the unpruned table would be no evidence at all.

use std::path::PathBuf;

use darkhold_db::{Backend, Database};

fn scratch_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "darkhold-prune-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

async fn exec(db: &Database, sql: &str) {
    match db.backend() {
        Backend::Sqlite => sqlx::query(sql)
            .execute(db.sqlite_pool().expect("sqlite"))
            .await
            .map(|_| ()),
        Backend::Postgres => sqlx::query(sql)
            .execute(db.postgres_pool().expect("postgres"))
            .await
            .map(|_| ()),
    }
    .expect("statement");
}

async fn count(db: &Database, sql: &str) -> i64 {
    match db.backend() {
        Backend::Sqlite => sqlx::query_scalar::<_, i64>(sql)
            .fetch_one(db.sqlite_pool().expect("sqlite"))
            .await,
        Backend::Postgres => sqlx::query_scalar::<_, i64>(sql)
            .fetch_one(db.postgres_pool().expect("postgres"))
            .await,
    }
    .expect("count")
}

/// Is `id` still present in `import_jobs`?
async fn job_exists(db: &Database, id: &str) -> bool {
    let sql = format!("SELECT count(*) FROM import_jobs WHERE id = '{id}'");
    count(db, &sql).await > 0
}

/// The rows `import_jobs` points at. Foreign keys are ON, so an import cannot be
/// seeded without its queue job, account, pseud and library item.
async fn seed_parents(db: &Database) {
    let ts = "2026-01-01T00:00:00Z";
    exec(
        db,
        &format!(
            "INSERT INTO accounts (id, email, created_at, updated_at, version)
             VALUES ('acct', 'a@example.invalid', '{ts}', '{ts}', 1)"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            "INSERT INTO pseuds (id, account_id, handle, display_name, created_at, updated_at, version)
             VALUES ('pseud', 'acct', 'a', 'A', '{ts}', '{ts}', 1)"
        ),
    )
    .await;
}

/// One import job plus `units` unit rows, written with literal ids so the same
/// statement is valid in both dialects.
async fn seed_job(db: &Database, job: &str, item: &str, state: &str, created: &str, units: i64) {
    let now = "2026-01-01T00:00:00Z";
    // The queue row this import rides on: import_jobs.job_id is a NOT NULL
    // unique reference to jobs, with ON DELETE CASCADE in the other direction.
    exec(
        db,
        &format!(
            "INSERT INTO jobs (id, kind, state, available_at, created_at, updated_at)
             VALUES ('{job}-job', 'import', 'queued', '{created}', '{created}', '{created}')"
        ),
    )
    .await;
    // The library item the import produced; ON DELETE SET NULL, so it outlives
    // the import and a second import of the same item reuses it.
    // Portable "insert if absent": a library item outlives its imports and
    // several imports of the same item share one, which the unique key on
    // (account_id, source_key, source_work_key) enforces.
    exec(
        db,
        &format!(
            "INSERT INTO library_items
                (id, account_id, source_key, source_work_key, title, source_url,
                 created_at, updated_at, version)
             SELECT '{item}', 'acct', 'fanfic', 'w-{item}', 'T', 'https://example.invalid/w',
                    '{created}', '{created}', 1
             WHERE NOT EXISTS (SELECT 1 FROM library_items WHERE id = '{item}')"
        ),
    )
    .await;
    exec(
        db,
        &format!(
            // Every NOT NULL column of import_jobs. SQLite runs with foreign_keys
            // OFF by default, so the parent rows (jobs/accounts/pseuds) need not
            // exist here; the columns that are NOT NULL still must be supplied.
            "INSERT INTO import_jobs (id, job_id, account_id, pseud_id, source_key,
                                      source_url, destination_type, dry_run, state,
                                      library_item_id, created_at, updated_at, version)
             VALUES ('{job}', '{job}-job', 'acct', 'pseud', 'fanfic',
                     'https://example.invalid/x', 'library', 0, '{state}',
                     '{item}', '{created}', '{created}', 1)"
        ),
    )
    .await;
    let _ = (now, units);
    for n in 0..units {
        exec(
            db,
            &format!(
                "INSERT INTO import_units (id, import_job_id, library_item_id, source_unit_key,
                                           ordinal, title, state, created_at, updated_at)
                 VALUES ('{job}-u{n}', '{job}', '{item}', 'k{n}', {n} + 1, 'c{n}', 'stored',
                         '{created}', '{created}')"
            ),
        )
        .await;
    }
}

#[tokio::test]
async fn prune_keeps_the_newest_import_per_item_and_every_live_one() {
    let dir = scratch_dir("main");
    let admin_url = std::env::var("DARKHOLD_TEST_PG_URL").ok();
    let db = match admin_url.as_deref() {
        Some(admin_url) if !admin_url.trim().is_empty() => {
            use std::sync::atomic::{AtomicU32, Ordering};
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "dh_test_prune_{}_{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed)
            );
            test_support::empty_postgres(admin_url, &name)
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
    darkhold_db::migrate::apply(&db).await.expect("migrate");
    seed_parents(&db).await;

    let item = "11111111-1111-1111-1111-111111111111";
    // Old terminal imports of one item: two superseded, one newest.
    seed_job(&db, "aaaa0000-0000-0000-0000-000000000001", item, "completed", "2026-01-01T00:00:00Z", 3).await;
    seed_job(&db, "aaaa0000-0000-0000-0000-000000000002", item, "completed", "2026-01-02T00:00:00Z", 3).await;
    seed_job(&db, "aaaa0000-0000-0000-0000-000000000003", item, "completed", "2026-01-03T00:00:00Z", 3).await;

    // A live import, older than every terminal one: never prunable.
    seed_job(&db, "bbbb0000-0000-0000-0000-000000000004", item, "running", "2025-06-01T00:00:00Z", 2).await;

    // A second item with a single import: newest by definition, so kept.
    let item2 = "22222222-2222-2222-2222-222222222222";
    seed_job(&db, "cccc0000-0000-0000-0000-000000000005", item2, "completed", "2026-01-01T00:00:00Z", 2).await;

    let before = count(&db, "SELECT count(*) FROM import_units").await;
    assert_eq!(before, 3 + 3 + 3 + 2 + 2, "seeded unit rows");

    // Cutoff after every seed, so the window does not shield the old rows.
    let cutoff = time::OffsetDateTime::parse(
        "2026-06-01T00:00:00Z",
        &time::format_description::well_known::Rfc3339,
    )
    .expect("cutoff");
    let pruned = darkhold_db::imports::prune_superseded_import_units(&db, cutoff, 1)
        .await
        .expect("prune");
    assert_eq!(pruned, 2, "two superseded import jobs removed");

    // 1. The newest import survives, with its units.
    assert!(job_exists(&db, "aaaa0000-0000-0000-0000-000000000003").await, "newest kept");
    // 2. The superseded ones are gone.
    assert!(!job_exists(&db, "aaaa0000-0000-0000-0000-000000000001").await, "oldest pruned");
    assert!(!job_exists(&db, "aaaa0000-0000-0000-0000-000000000002").await, "middle pruned");
    // 3. The live job is untouched even though it is the oldest row in the table.
    assert!(job_exists(&db, "bbbb0000-0000-0000-0000-000000000004").await, "running kept");
    // 4. A single-import item keeps its only import.
    assert!(job_exists(&db, "cccc0000-0000-0000-0000-000000000005").await, "sole import kept");

    // Units cascade: what is left is the newest (3) + live (2) + sole (2).
    let after = count(&db, "SELECT count(*) FROM import_units").await;
    assert_eq!(after, 3 + 2 + 2, "units removed with their jobs");

    // Running it again must be a no-op, not a second sweep that eats the newest.
    let again = darkhold_db::imports::prune_superseded_import_units(&db, cutoff, 1)
        .await
        .expect("prune again");
    assert_eq!(again, 0, "idempotent: nothing left to prune");
    assert!(job_exists(&db, "aaaa0000-0000-0000-0000-000000000003").await, "newest still kept");
    let _ = dir;
}

#[tokio::test]
async fn prune_respects_the_window_and_keep_per_item() {
    let dir = scratch_dir("window");
    let config = darkhold_db::DatabaseConfig::new(format!(
        "sqlite://{}/darkhold.sqlite?mode=rwc",
        dir.display()
    ));
    let db = Database::connect(&config).await.expect("connect");
    darkhold_db::migrate::apply(&db).await.expect("migrate");
    seed_parents(&db).await;

    let item = "33333333-3333-3333-3333-333333333333";
    seed_job(&db, "dddd0000-0000-0000-0000-000000000001", item, "completed", "2026-01-01T00:00:00Z", 1).await;
    seed_job(&db, "dddd0000-0000-0000-0000-000000000002", item, "completed", "2026-01-02T00:00:00Z", 1).await;
    seed_job(&db, "dddd0000-0000-0000-0000-000000000003", item, "completed", "2026-01-03T00:00:00Z", 1).await;

    // A cutoff BEFORE the seeds: nothing is old enough, so nothing goes.
    let young = time::OffsetDateTime::parse(
        "2025-12-01T00:00:00Z",
        &time::format_description::well_known::Rfc3339,
    )
    .expect("cutoff");
    assert_eq!(
        darkhold_db::imports::prune_superseded_import_units(&db, young, 1)
            .await
            .expect("prune"),
        0,
        "window shields recent imports"
    );

    // keep_per_item = 2 keeps the two newest, dropping only the oldest.
    let old = time::OffsetDateTime::parse(
        "2026-06-01T00:00:00Z",
        &time::format_description::well_known::Rfc3339,
    )
    .expect("cutoff");
    assert_eq!(
        darkhold_db::imports::prune_superseded_import_units(&db, old, 2)
            .await
            .expect("prune"),
        1,
        "keep=2 drops exactly the oldest"
    );
    assert!(!job_exists(&db, "dddd0000-0000-0000-0000-000000000001").await, "oldest gone");
    assert!(job_exists(&db, "dddd0000-0000-0000-0000-000000000002").await, "second kept");
    assert!(job_exists(&db, "dddd0000-0000-0000-0000-000000000003").await, "newest kept");
    let _ = dir;
}
