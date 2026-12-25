//! Darkhold — composition root.
//!
//! The binary is deliberately thin: this crate owns configuration, logging,
//! startup safety, the HTTP surface and the operational commands. Domain rules
//! live in `darkhold-domain`; persistence lives in `darkhold-db`.
//!
//! Architecture decision: a modular monolith with a worker mode, per spec §2.1.
//! One executable means one thing to deploy, back up, and reason about, which
//! matters far more on a single self-hosted machine than the theoretical
//! elasticity of separate services.

pub mod ai;
pub mod ap_delivery;
pub mod assets;
pub mod spa_routes;
pub mod atproto;
pub mod auth;
pub mod bulk_export;
pub mod cli;
pub mod config;
pub mod crypto;
pub mod cursor;
pub mod derivative;
pub mod discovery_embedding;
pub mod doctor;
pub mod embeddings_provider;
pub mod entity_backfill;
pub mod entity_extract;
pub mod estate_search;
pub mod exports;
pub mod facets_cache;
// The HTTP half of a feed: which format, what content type, what ETag. Rendering lives in `commons-feed`.
pub mod alerts;
pub mod directory_seed;
pub mod feed_http;
pub mod fff;
pub mod fixity;
pub mod html;
pub mod http;
pub mod http_signature;
pub mod imports;
pub mod inbox;
pub mod keys;
pub mod lib_diff;
pub mod lib_sync;
pub mod lib_tag;
pub mod library_updates;
pub mod limiter;
pub mod logging;
pub mod longevity;
pub mod loops;
pub mod media_fetch;
pub mod media_job;
pub mod membership;
pub mod metrics;
pub mod narration;
pub mod note_link_job;
pub mod payout_recalc;
pub mod peer_picks;
pub mod preservation_recheck;
pub mod privacy;
pub mod rating_watch;
pub mod rec_engine;
pub mod rec_preference;
pub mod rec_shadow;
pub mod revisions;
pub mod routes;
pub mod work_lifecycle;
// ADR 0016: the bridge between darkhold's rows and the shared taste fold.
pub mod profile_fetch;
pub mod safety;
pub mod secrets;
pub mod seed;
pub mod seed_read_list;
pub mod server;
pub mod source_sync;
pub mod state;
pub mod surface_gravity;
pub mod taste;
pub mod taste_knobs;
pub mod taste_notify;
pub mod taste_source;
pub mod tts;
// M45-77 Step 7: trope proposal authority.
pub mod trope_authority;
pub mod version;
pub mod warmth;
pub mod webhook_delivery;
pub mod webhook_sender;
pub mod worker;
// M45-22 (§54): the WIP completion notifier.
pub mod wip_watch;

use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::Parser;
use darkhold_db::Database;

use darkhold_domain::jobs::{JobKind, RetryPolicy};

use crate::cli::{Cli, Command, LibCommand};
use crate::config::Config;
use crate::state::AppState;

/// Parse arguments, load configuration, and dispatch.
pub async fn run(cli: Cli) -> Result<ExitCode> {
    let config = Config::load(&cli.global)?;
    logging::init(&config.logging)?;

    tracing::debug!(
        environment = config.environment.as_str(),
        build = %version::build_id(),
        config_file = ?config.config_path,
        "configuration resolved"
    );

    match cli.command {
        Command::Serve(args) => {
            // Refuse to start a misconfigured production instance *before*
            // opening the database, so the failure cannot have side effects.
            safety::validate_for_startup(&config)?;
            let db = connect(&config).await?;
            server::serve(config, db, &args).await?;
            Ok(ExitCode::SUCCESS)
        }

        Command::Migrate(args) => {
            let db = connect(&config).await?;
            migrate_command(&config, &db, args).await?;
            db.close().await;
            Ok(ExitCode::SUCCESS)
        }

        Command::Seed(args) => {
            if let Some(crate::cli::SeedSource::ReadList(read_list)) = &args.source {
                return seed_read_list::run(&config, read_list).await;
            }
            let db = connect(&config).await?;
            let summary = seed::run(&config, &db, &args).await?;
            print_seed_summary(&summary, &config);
            db.close().await;
            Ok(ExitCode::SUCCESS)
        }

        Command::Worker(args) => {
            let db = connect(&config).await?;
            let state = AppState::new(config.clone(), db);
            let worker = worker::Worker::new(worker::WorkerOptions::default());
            let shutdown = server::shutdown_signal();
            if args.once {
                let report = worker.run_once(&state).await?;
                print_pass_report(&report);
            } else {
                tracing::info!(worker = %worker.options().id, "worker started");
                worker.run(&state, shutdown).await?;
            }
            state.db().close().await;
            Ok(ExitCode::SUCCESS)
        }

        Command::Maintain(args) => {
            let db = connect(&config).await?;
            for task in MAINTENANCE_TASKS {
                if args.dry_run {
                    println!("would queue {task}");
                    continue;
                }
                let job_id = darkhold_db::jobs::enqueue(
                    &db,
                    JobKind::Maintenance,
                    &serde_json::json!({ "task": task }).to_string(),
                    None,
                    None,
                    0,
                    &RetryPolicy::default(),
                )
                .await?;
                println!("queued {task} as {job_id}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Lib(args) => match args.command {
            LibCommand::Diff(args) => {
                let db = connect(&config).await?;
                let report = lib_diff::diff(&db, &args.mirror, args.account.as_deref()).await?;
                print!("{}", lib_diff::render_report(&report));
                db.close().await;
                Ok(ExitCode::SUCCESS)
            }
            LibCommand::Push(args) => {
                if !args.dry_run {
                    eprintln!("lib push is dry-run only; no bulk write is enabled in this build");
                    return Ok(ExitCode::FAILURE);
                }
                let db = connect(&config).await?;
                let plan = lib_diff::push_plan(&db, &args.mirror, args.account.as_deref()).await?;
                print!("{}", lib_diff::render_plan(&plan));
                db.close().await;
                Ok(ExitCode::SUCCESS)
            }
            LibCommand::Sync(args) => {
                let db = connect(&config).await?;
                let changes =
                    lib_sync::read_changes(&db, args.since.as_deref(), args.account.as_deref())
                        .await?;
                let watermark = changes
                    .iter()
                    .map(|change| change.updated_at.as_str())
                    .max()
                    .unwrap_or(args.since.as_deref().unwrap_or("0000-01-01T00:00:00Z"))
                    .to_owned();
                let report = lib_sync::write_mirror(&args.to, &changes, &watermark).await?;
                println!(
                    "synced {} library rows and {} work rows; watermark {}",
                    report.library_rows, report.work_rows, report.watermark
                );
                db.close().await;
                Ok(ExitCode::SUCCESS)
            }
            LibCommand::Tag(tag) => {
                let csv = tokio::fs::read_to_string(&tag.from_csv)
                    .await
                    .with_context(|| format!("reading {}", tag.from_csv.display()))?;
                let parsed = lib_tag::parse_tag_csv(&csv);
                let db = connect(&config).await?;
                let applied = lib_tag::apply(&db, &parsed).await?;
                print!("{}", lib_tag::render_report(&parsed));

                let rollback = tag.rollback.unwrap_or_else(|| {
                    let mut path = tag.from_csv.clone().into_os_string();
                    path.push(".rollback.sql");
                    path.into()
                });
                let mut sql = String::new();
                for row in &applied {
                    sql.push_str(&lib_tag::rollback_sql(row));
                }
                tokio::fs::write(&rollback, sql)
                    .await
                    .with_context(|| format!("writing {}", rollback.display()))?;
                println!("rollback written to {}", rollback.display());
                db.close().await;
                Ok(if parsed.errors.is_empty() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                })
            }
        },

        Command::Fff(args) => {
            let db = connect(&config).await?;
            let summary = fff::run_cli(&db, &config, &args).await?;
            if !args.json {
                println!(
                    "{} imported, {} skipped, {} failed",
                    summary.imported, summary.skipped, summary.failed
                );
            }
            db.close().await;
            Ok(if summary.failed == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }

        Command::Doctor(args) => {
            let report = doctor::run(&config, &args).await;
            print!("{}", doctor::render(&report));
            let failed = report.has_failures() || (args.strict && report.has_warnings());
            Ok(if failed {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            })
        }
    }
}

/// The recurring maintenance tasks, in the order they are queued.
///
/// A list rather than a match arm so the CLI and the worker's task names cannot
/// drift: this is the only place a task name is written for scheduling, and the
/// worker's own `match` refuses anything it does not know.
/// The recurring maintenance jobs the CLI can queue by name.
///
/// `purge_slots` is here for the same reason `purge_exports` is: a retention
/// rule nobody runs is not a retention rule. The worker's match arm and this
/// list have to agree, and `milestone_7.rs` pins that they do.
pub const MAINTENANCE_TASKS: [&str; 4] =
    ["reap_jobs", "collect_blobs", "purge_exports", "purge_slots"];

/// What one `worker --once` pass did, for an operator watching the queue move.
fn print_pass_report(report: &worker::PassReport) {
    println!(
        "outbox: {} delivered, {} failed, {} deferred (no handler in this build)",
        report.outbox_delivered, report.outbox_failed, report.outbox_deferred
    );
    match &report.job {
        Some((id, state)) => println!("job {id}: {}", state.as_str()),
        None => println!("job: none was waiting"),
    }
}

/// Open the database configured for this instance.
pub async fn connect(config: &Config) -> Result<Database> {
    Database::connect(&config.database).await.with_context(|| {
        format!(
            "connecting to {} as {}",
            config.database.url,
            config.environment.as_str()
        )
    })
}

async fn migrate_command(
    config: &Config,
    db: &Database,
    args: crate::cli::MigrateArgs,
) -> Result<()> {
    use darkhold_db::migrate;

    let backend = db.backend();
    let known = migrate::catalogue(backend);

    if args.status {
        let applied = migrate::applied(db).await?;
        let pending = migrate::pending(db).await?;

        println!(
            "backend:   {}\nurl:       {}\ncompiled:  {} migration(s)\n",
            backend.as_str(),
            config.database.url,
            known.len()
        );

        for migration in known {
            let id = migration.id();
            match applied.iter().find(|row| row.id == id) {
                Some(row) => println!("  applied  {id}  ({})", row.applied_at),
                None => println!("  pending  {id}"),
            }
        }

        println!("\n{} applied, {} pending", applied.len(), pending.len());
        return Ok(());
    }

    let report = db.migrate().await?;
    if report.applied.is_empty() {
        println!(
            "schema already up to date: {} migration(s) applied on this {} database",
            report.already_applied.len(),
            report.backend.as_str()
        );
    } else {
        println!(
            "applied {} migration(s) to the {} database:",
            report.applied.len(),
            report.backend.as_str()
        );
        for id in &report.applied {
            println!("  {id}");
        }
    }
    Ok(())
}

fn print_seed_summary(summary: &seed::SeedSummary, config: &Config) {
    println!(
        "Development data ready in the {} environment.",
        config.environment.as_str()
    );
    if summary.reset {
        println!("(previous development identity data was removed first)");
    }
    println!("\n  sign in as:  {}", summary.email);
    println!("  password:    {}", summary.password);
    println!("  account id:  {}", summary.account_id);
    println!("\n  pseuds:");
    for (handle, id) in &summary.pseuds {
        println!("    @{handle}  ({id})");
    }
    println!(
        "\nThis account is a development fixture. Never run `seed` against an \
         instance holding real content."
    );
}

/// Entry point used by `main.rs`.
pub async fn main_entry() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(code) => code,
        Err(error) => {
            // `{error:#}` prints the whole anyhow chain: the operator needs the
            // root cause, not just "connection failed".
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// An instant in RFC 3339 UTC, which is the only timestamp format stored.
///
/// One function because the format is a storage contract: two modules that
/// format the same instant differently produce rows that compare wrongly and
/// cursors that skip pages.
#[must_use]
pub fn format_rfc3339(at: time::OffsetDateTime) -> String {
    at.format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| at.to_string())
}
