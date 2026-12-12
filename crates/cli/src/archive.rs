//! TA1 — operator verbs for private cross-archive taste ranking.
//!
//! `rank` prints a private ranking; `bodies` enqueues body-store imports for
//! the top candidates. Both read the catalogue directly because this is data
//! curation, not a reader-facing API. Every mutation previews by default.

use clap::{Args, Subcommand};
use darkhold_db::{imports, jobs, syndication, Database, DatabaseConfig};
use darkhold_domain::jobs::{JobKind, RetryPolicy};
use darkhold_domain::{AccountId, ImportJobId};
use darkhold_scrapers::sources::adapter_key_for;
use darkhold_scrapers::Catalogue;
use darkhold_taste::curation::{score, Candidate};
use serde::Deserialize;
use std::path::PathBuf;
use url::Url;

use crate::archive_preferences::load;
use crate::rec::{environment, Failure};

#[derive(Debug, Clone, Args)]
pub struct ArchiveArgs {
    /// Instance database URL.
    #[arg(long)]
    pub db_url: String,
    /// Account that owns the syndicated catalogue works.
    #[arg(long)]
    pub account: String,
    /// Pseud for body imports. Required for `bodies`.
    #[arg(long)]
    pub pseud: Option<String>,
    /// Private 0600 preferences file.
    #[arg(long, default_value = "config/darkhold-taste.local.json")]
    pub prefs: PathBuf,
    #[command(subcommand)]
    pub command: ArchiveCommand,
}

#[derive(Debug, Clone, Subcommand)]
pub enum ArchiveCommand {
    /// Print ranked candidates without writing anything.
    Rank {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Enqueue body-store imports for the top candidates.
    Bodies {
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Enqueue body-store imports for metadata-only catalogue rows, newest first.
    ///
    /// This is the backlog path, not the taste ranker: it reads no preference file and scores
    /// nothing. Use it to materialise rows whose source was recorded but whose body was never
    /// fetched, including the short `sb`/`sv`/`qq` keys that the catalogue registry resolves.
    Backlog {
        /// Only this `library_items.source_key` (for example `sb`, `sv` or `qq`).
        #[arg(long)]
        source: Option<String>,
        /// Maximum rows to inspect in this run.
        #[arg(long)]
        limit: Option<usize>,
    },
}

#[derive(Debug, Deserialize)]
struct ProvenanceTags {
    #[serde(default)]
    tags: Vec<String>,
}

/// Only public HTTP(S) URLs on an adapter-backed, body-reading source may be
/// enqueued. Local EPUB paths in the reading list have no adapter and previously
/// became jobs that failed with `no adapter for source "archive"`.
fn body_fetchable(source_url: &str) -> bool {
    let Ok(parsed) = Url::parse(source_url) else {
        return false;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let Ok(catalogue) = Catalogue::bundled() else {
        return false;
    };
    catalogue
        .by_host(host)
        .is_some_and(|entry| entry.adapter.is_some() && entry.bodies.may_read_bodies())
}

struct Ranked {
    item_id: String,
    source_key: String,
    source_url: String,
    score: f64,
    reason: String,
}

fn tags_from(provenance: &str) -> Vec<String> {
    serde_json::from_str::<ProvenanceTags>(provenance)
        .map(|value| value.tags)
        .unwrap_or_default()
}

pub async fn run(cli: &crate::Cli, args: &ArchiveArgs) -> Result<(), Failure> {
    let account = args
        .account
        .parse::<AccountId>()
        .map_err(|error| environment(format!("invalid --account: {error}")))?;

    let (requested_limit, apply) = match &args.command {
        ArchiveCommand::Rank { .. } => (None, false),
        ArchiveCommand::Bodies { limit } => {
            let cap = limit.unwrap_or(usize::MAX);
            let apply = crate::safety::mutating(
                cli,
                &format!("enqueue at most {cap} private body imports"),
            )?;
            (Some(cap), apply)
        }
        ArchiveCommand::Backlog { limit, .. } => {
            let cap = limit.unwrap_or(usize::MAX);
            let apply = crate::safety::mutating(
                cli,
                &format!("enqueue at most {cap} catalogue backlog body imports"),
            )?;
            (Some(cap), apply)
        }
    };

    let db = Database::connect(&DatabaseConfig::new(&args.db_url))
        .await
        .map_err(|error| environment(error.to_string()))?;

    if let ArchiveCommand::Backlog { source, .. } = &args.command {
        return run_backlog(
            &db,
            account,
            source.as_deref(),
            requested_limit.expect("backlog cap set above"),
            apply,
            args.pseud.as_deref(),
        )
        .await;
    }

    let prefs = load(&args.prefs).map_err(|error| environment(error.to_string()))?;
    let rows = darkhold_db::taste_curation::candidates(&db, &account.to_string(), 100_000)
        .await
        .map_err(|error| environment(error.to_string()))?;
    let mut excluded = 0usize;
    let mut ranked: Vec<Ranked> = Vec::new();
    for row in rows {
        let scored = score(
            &prefs.preference,
            &Candidate {
                title: row.title,
                summary: row.summary,
                tags: tags_from(&row.provenance_json),
            },
        );
        if scored.excluded {
            excluded += 1;
            continue;
        }
        if scored.value <= 0.0 {
            continue;
        }
        ranked.push(Ranked {
            item_id: row.library_item_id,
            source_key: row.source_key,
            source_url: row.source_url,
            score: scored.value,
            reason: scored.reason,
        });
    }
    ranked.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.item_id.cmp(&b.item_id))
    });

    match &args.command {
        ArchiveCommand::Rank { limit } => {
            println!(
                "preference-source-terms={} excluded={}",
                prefs.source_terms, excluded
            );
            for row in ranked.into_iter().take(*limit) {
                println!(
                    "rank item={} score={:.2} reason={} url={}",
                    row.item_id, row.score, row.reason, row.source_url
                );
            }
        }
        ArchiveCommand::Bodies { .. } => {
            let cap = requested_limit.expect("body cap set above");
            let selected: Vec<Ranked> = ranked.into_iter().take(cap).collect();
            let mut queued = 0usize;
            let mut skipped_existing = 0usize;
            let mut skipped_unfetchable = 0usize;
            for row in selected {
                if !body_fetchable(&row.source_url) {
                    skipped_unfetchable += 1;
                    continue;
                }
                let key = format!("body:{}", row.item_id);
                if jobs::exists_by_idempotency_key(&db, &key)
                    .await
                    .map_err(|error| environment(error.to_string()))?
                {
                    skipped_existing += 1;
                    continue;
                }
                if !apply {
                    println!(
                        "would queue body item={} score={:.2} url={}",
                        row.item_id, row.score, row.source_url
                    );
                    continue;
                }
                let import_id = ImportJobId::new().to_string();
                let job_id = jobs::enqueue(
                    &db,
                    JobKind::Import,
                    &serde_json::json!({
                        "import_job_id": import_id,
                        "body_policy": "store"
                    })
                    .to_string(),
                    Some(&key),
                    Some(account),
                    0,
                    &RetryPolicy::default(),
                )
                .await
                .map_err(|error| environment(error.to_string()))?;
                imports::create_import_job(
                    &db,
                    &import_id,
                    &job_id.to_string(),
                    &account.to_string(),
                    &resolve_pseud(&db, account, &row.source_key, args.pseud.as_deref()).await?,
                    &row.source_key,
                    &row.source_url,
                    "library",
                    false,
                )
                .await
                .map_err(|error| environment(error.to_string()))?;
                queued += 1;
            }
            println!(
                "body-select queued={queued} skipped_existing={skipped_existing} skipped_unfetchable={skipped_unfetchable} cap={cap} applied={apply}"
            );
        }
        ArchiveCommand::Backlog { .. } => {
            unreachable!("the backlog branch returned before ranking")
        }
    }
    Ok(())
}

async fn run_backlog(
    db: &Database,
    account: AccountId,
    source: Option<&str>,
    cap: usize,
    apply: bool,
    explicit_pseud: Option<&str>,
) -> Result<(), Failure> {
    let limit = i64::try_from(cap).unwrap_or(i64::MAX);
    let rows =
        darkhold_db::taste_curation::catalogue_candidates(db, &account.to_string(), source, limit)
            .await
            .map_err(|error| environment(error.to_string()))?;

    let mut queued = 0usize;
    let mut would_queue = 0usize;
    let mut skipped_existing = 0usize;
    let mut skipped_local = 0usize;
    let mut skipped_unfetchable = 0usize;

    for row in rows {
        if !row.source_url.starts_with("http://") && !row.source_url.starts_with("https://") {
            skipped_local += 1;
            continue;
        }
        if !body_fetchable(&row.source_url) {
            skipped_unfetchable += 1;
            continue;
        }
        let key = format!("body:{}", row.library_item_id);
        if jobs::exists_by_idempotency_key(db, &key)
            .await
            .map_err(|error| environment(error.to_string()))?
        {
            skipped_existing += 1;
            continue;
        }
        if !apply {
            println!(
                "would queue backlog item={} source={} url={}",
                row.library_item_id, row.source_key, row.source_url
            );
            would_queue += 1;
            continue;
        }

        let pseud = resolve_pseud(db, account, &row.source_key, explicit_pseud).await?;
        let import_id = ImportJobId::new().to_string();
        let job_id = jobs::enqueue(
            db,
            JobKind::Import,
            &serde_json::json!({
                "import_job_id": import_id,
                "body_policy": "store"
            })
            .to_string(),
            Some(&key),
            Some(account),
            0,
            &RetryPolicy::default(),
        )
        .await
        .map_err(|error| environment(error.to_string()))?;
        imports::create_import_job(
            db,
            &import_id,
            &job_id.to_string(),
            &account.to_string(),
            &pseud,
            &row.source_key,
            &row.source_url,
            "library",
            false,
        )
        .await
        .map_err(|error| environment(error.to_string()))?;
        queued += 1;
    }

    println!(
        "backlog queued={queued} would_queue={would_queue} skipped_existing={skipped_existing} skipped_local={skipped_local} skipped_unfetchable={skipped_unfetchable} cap={cap} applied={apply}"
    );
    Ok(())
}

/// Find or create the per-source pseud that owns a catalogue import.
///
/// The source catalogue's display name is used for a newly created pseud, so a reader sees
/// "SpaceBattles" rather than a database key. A caller-supplied pseud wins, which keeps the
/// operator's explicit attribution possible.
async fn resolve_pseud(
    db: &Database,
    account: AccountId,
    source_key: &str,
    explicit: Option<&str>,
) -> Result<String, Failure> {
    if let Some(pseud) = explicit {
        return Ok(pseud.to_owned());
    }
    let canonical = adapter_key_for(source_key);
    let catalogue = Catalogue::bundled().ok();
    let entry = catalogue
        .as_ref()
        .and_then(|catalogue| catalogue.get(source_key));
    // A catalogue entry's own id is the pseud key, so a backlog import and the periodic sync
    // attribute a work to the same source pseud. The short database aliases (`sb`, `sv`, `qq`)
    // have no entry of their own, so they use the adapter key instead.
    let pseud_key = if entry.is_some() {
        source_key
    } else {
        canonical
    };
    let display = entry
        .map(|entry| entry.name.clone())
        .or_else(|| {
            catalogue
                .as_ref()
                .and_then(|catalogue| catalogue.get(canonical))
                .map(|entry| entry.name.clone())
        })
        .unwrap_or_else(|| pseud_key.to_owned());
    syndication::ensure_pseud(db, account, pseud_key, &display)
        .await
        .map(|pseud| pseud.to_string())
        .map_err(|error| environment(format!("could not create a pseud for {pseud_key}: {error}")))
}
