//! FanFicFare import bridge.
//!
//! The bridge is deliberately outside the per-site scraper adapters: FanFicFare
//! already knows the sources, the adult gates and the block-page workarounds,
//! and its EPUB is a stable representation of the story. A small Python helper
//! turns one URL into a JSON bundle; this module writes that bundle through the
//! same content functions a normal import uses.
//!
//! The database is the only destination. No FFF output is stored in the repo
//! and the helper's temporary EPUB is deleted with its temporary directory.

use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use darkhold_db::content::{self, RevisionInput};
use darkhold_db::{imports, taxonomy, tombstones, Backend, Database};
use darkhold_domain::document::Document;
use darkhold_domain::exports::html_to_text;
use darkhold_domain::policy::{Actor, AgeState};
use darkhold_domain::{AccountId, PseudId};
use darkhold_scrapers::sanitize::sanitize_fragment;

use crate::cli::FffArgs;
use crate::config::Config;

/// One chapter as the helper found it in the EPUB spine.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FffChapter {
    pub title: String,
    pub html: String,
}

/// The JSON contract between `tools/fff_story.py` and this module.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FffBundle {
    pub source_url: String,
    pub story_id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub author_url: Option<String>,
    #[serde(default)]
    pub summary: String,
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub word_count: Option<i64>,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub rating: String,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub characters: Vec<String>,
    #[serde(default)]
    pub relationships: Vec<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    pub chapters: Vec<FffChapter>,
}

fn default_language() -> String {
    "en".to_owned()
}

fn default_status() -> String {
    "unknown".to_owned()
}

/// One library row the importer may turn into a work.
#[derive(Debug, Clone)]
pub struct FffTarget {
    pub library_item_id: String,
    pub account_id: String,
    pub source_key: String,
    pub source_work_key: String,
    pub source_url: String,
    pub work_id: Option<String>,
}

/// What one import did.
#[derive(Debug, Clone, Serialize)]
pub struct FffImportReport {
    pub source_key: String,
    pub source_url: String,
    pub work_id: String,
    pub units: usize,
    pub tags: usize,
    pub skipped: Option<String>,
}

/// Aggregate for one CLI invocation.
#[derive(Debug, Default, Serialize)]
pub struct FffRunSummary {
    pub imported: usize,
    pub skipped: usize,
    pub failed: usize,
}

/// Locations and limits for the FFF process.
#[derive(Debug, Clone)]
pub struct FffOptions {
    pub script: PathBuf,
    pub fff_bin: PathBuf,
    pub solver_url: Option<String>,
    pub config: Option<PathBuf>,
    pub timeout: Duration,
    pub username: Option<String>,
    pub password: Option<String>,
}

impl FffOptions {
    fn from_args(args: &FffArgs, config: &Config) -> Self {
        let script = args
            .fff_script
            .clone()
            .or_else(|| std::env::var("DARKHOLD_FFF_SCRIPT").ok().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("tools/fff_story.py"));
        let fff_bin = args
            .fff_bin
            .clone()
            .or_else(|| std::env::var("DARKHOLD_FFF_BIN").ok().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("fanficfare"));
        Self {
            script,
            fff_bin,
            solver_url: config.imports.solver_url.clone(),
            config: args.fff_config.clone(),
            timeout: Duration::from_secs(360),
            username: std::env::var("DARKHOLD_FFF_USERNAME").ok(),
            password: std::env::var("DARKHOLD_FFF_PASSWORD").ok(),
        }
    }
}

/// Run the Python helper and parse its bundle.
pub async fn fetch(url: &str, options: &FffOptions) -> Result<FffBundle> {
    if let Ok(path) = std::env::var("DARKHOLD_FFF_FIXTURE") {
        let bytes = tokio::fs::read(&path)
            .await
            .with_context(|| format!("reading FFF fixture {path}"))?;
        let bundle: FffBundle =
            serde_json::from_slice(&bytes).context("parsing the FFF fixture")?;
        if bundle.chapters.is_empty() {
            bail!("the FFF fixture has no chapters");
        }
        return Ok(bundle);
    }

    let mut command = tokio::process::Command::new("python3");
    command
        .arg(&options.script)
        .arg("--url")
        .arg(url)
        .arg("--fff-bin")
        .arg(&options.fff_bin)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    if let Some(solver) = &options.solver_url {
        command.arg("--solver-url").arg(solver);
    }
    if let Some(config) = &options.config {
        command.arg("--config").arg(config);
    }
    if let Some(username) = &options.username {
        command.env("DARKHOLD_FFF_USERNAME", username);
    }
    if let Some(password) = &options.password {
        command.env("DARKHOLD_FFF_PASSWORD", password);
    }

    let output = tokio::time::timeout(options.timeout, command.output())
        .await
        .map_err(|_| anyhow::anyhow!("FanFicFare timed out after {:?}", options.timeout))?
        .context("starting the FanFicFare helper")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!("FanFicFare helper failed: {}", stderr.trim());
    }
    let bundle: FffBundle = serde_json::from_slice(&output.stdout)
        .context("FanFicFare returned a bundle that is not valid JSON")?;
    if bundle.chapters.is_empty() {
        bail!("FanFicFare returned no chapters for {url}");
    }
    Ok(bundle)
}

/// Select backlog rows, oldest first.
async fn load_backlog(
    db: &Database,
    source_key: Option<&str>,
    limit: i64,
) -> Result<Vec<FffTarget>> {
    let limit = limit.clamp(1, 500);
    let sql = db.sql(
        "SELECT id, account_id, source_key, source_work_key, source_url
           FROM library_items
          WHERE work_id IS NULL AND source_url <> ''
            AND (? IS NULL OR source_key = ?)
          ORDER BY created_at ASC LIMIT ?",
        "SELECT id::text, account_id::text, source_key, source_work_key, source_url
           FROM library_items
          WHERE work_id IS NULL AND source_url <> ''
            AND ($1::text IS NULL OR source_key = $1)
          ORDER BY created_at ASC LIMIT $2",
    );
    let rows: Vec<(String, String, String, String, String)> = match db.backend() {
        Backend::Sqlite => {
            sqlx::query_as(&sql)
                .bind(source_key)
                .bind(source_key)
                .bind(limit)
                .fetch_all(db.sqlite_pool().expect("sqlite handle"))
                .await?
        }
        Backend::Postgres => {
            sqlx::query_as(&sql)
                .bind(source_key)
                .bind(limit)
                .fetch_all(db.postgres_pool().expect("postgres handle"))
                .await?
        }
    };
    Ok(rows
        .into_iter()
        .map(
            |(id, account_id, source_key, source_work_key, source_url)| FffTarget {
                library_item_id: id,
                account_id,
                source_key,
                source_work_key,
                source_url,
                work_id: None,
            },
        )
        .collect())
}

async fn first_pseud_for(db: &Database, account_id: &str) -> Result<String> {
    let sql = db.sql(
        "SELECT id FROM pseuds
          WHERE account_id = ? AND deleted_at IS NULL
          ORDER BY created_at ASC LIMIT 1",
        "SELECT id::text FROM pseuds
          WHERE account_id = $1::uuid AND deleted_at IS NULL
          ORDER BY created_at ASC LIMIT 1",
    );
    let id: Option<String> = match db.backend() {
        Backend::Sqlite => {
            sqlx::query_scalar(&sql)
                .bind(account_id)
                .fetch_optional(db.sqlite_pool().expect("sqlite handle"))
                .await?
        }
        Backend::Postgres => {
            sqlx::query_scalar(&sql)
                .bind(account_id)
                .fetch_optional(db.postgres_pool().expect("postgres handle"))
                .await?
        }
    };
    id.ok_or_else(|| anyhow::anyhow!("account {account_id} has no pseud to own an import"))
}

fn source_pseud(source_key: &str) -> Option<&'static str> {
    match source_key {
        "sb" | "spacebattles" => Some("src-spacebattles"),
        "sv" | "sufficientvelocity" => Some("src-sufficientvelocity"),
        "qq" | "questionablequesting" => Some("src-questionablequesting"),
        _ => None,
    }
}

async fn pseud_for_source(db: &Database, account_id: &str, source_key: &str) -> Result<String> {
    let Some(handle) = source_pseud(source_key) else {
        return first_pseud_for(db, account_id).await;
    };
    let sql = db.sql(
        "SELECT id FROM pseuds
          WHERE account_id = ? AND handle = ? AND deleted_at IS NULL
          LIMIT 1",
        "SELECT id::text FROM pseuds
          WHERE account_id = $1::uuid AND handle = $2 AND deleted_at IS NULL
          LIMIT 1",
    );
    let id: Option<String> = match db.backend() {
        Backend::Sqlite => {
            sqlx::query_scalar(&sql)
                .bind(account_id)
                .bind(handle)
                .fetch_optional(db.sqlite_pool().expect("sqlite handle"))
                .await?
        }
        Backend::Postgres => {
            sqlx::query_scalar(&sql)
                .bind(account_id)
                .bind(handle)
                .fetch_optional(db.postgres_pool().expect("postgres handle"))
                .await?
        }
    };
    match id {
        Some(id) => Ok(id),
        None => first_pseud_for(db, account_id).await,
    }
}

/// Write one bundle as a work, its units and revisions.
///
/// The order is intentional: the library item exists before the bodies so a
/// failure leaves a readable stub; publication is best-effort, because a work
/// that exists as a draft is still preserved even if readiness refuses it.
pub async fn import_one(
    db: &Database,
    config: &Config,
    target: &FffTarget,
    bundle: &FffBundle,
    pseud: PseudId,
    dry_run: bool,
) -> Result<FffImportReport> {
    if target.work_id.is_some() {
        return Ok(FffImportReport {
            source_key: target.source_key.clone(),
            source_url: target.source_url.clone(),
            work_id: target.work_id.clone().unwrap_or_default(),
            units: 0,
            tags: 0,
            skipped: Some("library item already has a work".to_owned()),
        });
    }

    if dry_run {
        return Ok(FffImportReport {
            source_key: target.source_key.clone(),
            source_url: target.source_url.clone(),
            work_id: String::new(),
            units: bundle.chapters.len(),
            tags: bundle.tags.len(),
            skipped: Some("dry run; nothing was written".to_owned()),
        });
    }

    let now = darkhold_db::identity::now_rfc3339();
    if config.discovery.work_tombstones
        && tombstones::refuse(
            db,
            &bundle.title,
            &bundle.author,
            Some(bundle.language.as_str()),
            &now,
        )
        .await?
        .is_some()
    {
        bail!(
            "\"{}\" is taken down and must not be re-imported",
            bundle.title
        );
    }

    let input = imports::LibraryItemInput {
        title: bundle.title.clone(),
        author_text: bundle.author.clone(),
        author_url: bundle.author_url.clone(),
        summary: bundle.summary.clone(),
        language: Some(bundle.language.clone()),
        word_count: bundle.word_count,
        status: bundle.status.clone(),
        source_url: bundle.source_url.clone(),
        source_updated_at: bundle.updated_at.clone(),
        provenance_json: serde_json::json!({
            "source": target.source_key.clone(),
            "source_url": target.source_url.clone(),
            "engine": "fanficfare",
            "story_id": bundle.story_id.clone(),
            "rating": bundle.rating.clone(),
            "warnings": bundle.warnings.clone(),
            "characters": bundle.characters.clone(),
            "relationships": bundle.relationships.clone(),
            "tags": bundle.tags.clone(),
        })
        .to_string(),
    };
    // Backlog rows already exist and are often being updated by the source
    // syncer. Upserting them here would wait behind that syncer's row lock for
    // minutes before we even create the work. Use the row we selected; only a
    // URL import (which has no row yet) needs the upsert.
    let item_id = if target.library_item_id.is_empty() {
        imports::upsert_library_item(
            db,
            &target.account_id,
            &target.source_key,
            &target.source_work_key,
            &input,
        )
        .await?
        .id
    } else {
        target.library_item_id.clone()
    };

    let account = AccountId::from_str(&target.account_id)
        .map_err(|error| anyhow::anyhow!("import account is not an id: {error}"))?;
    let title = if bundle.title.trim().is_empty() {
        "Untitled import"
    } else {
        bundle.title.trim()
    };
    let work = content::create_work(db, pseud, title, Some("public")).await?;

    let mut units = 0usize;
    for (index, chapter) in bundle.chapters.iter().enumerate() {
        let sanitized = sanitize_fragment(&chapter.html, None);
        let plain = html_to_text(&sanitized);
        if plain.trim().is_empty() {
            continue;
        }
        let document = Document::from_plain(&plain);
        let mut revision = RevisionInput::from_document(&document, None);
        revision.sanitized_html = sanitized;
        revision.plain_text = plain;
        let chapter_title = if chapter.title.trim().is_empty() {
            format!("Chapter {}", index + 1)
        } else {
            chapter.title.trim().to_owned()
        };
        let unit = content::create_unit(db, work.id, &chapter_title).await?;
        content::append_revision(db, unit.id, work.id, pseud, &revision, None, None).await?;
        units += 1;
    }

    imports::set_library_item_work(db, &item_id, &work.id.to_string()).await?;

    let mut tags = 0usize;
    let mut seen = std::collections::HashSet::new();
    for raw in &bundle.tags {
        let label = raw.trim();
        if label.is_empty() || label.len() > 100 || !seen.insert(label.to_lowercase()) {
            continue;
        }
        match taxonomy::ensure_node_from_signal(db, "tag", label).await {
            Ok(node) => {
                match taxonomy::tag_work(
                    db,
                    &work.id.to_string(),
                    &node.id,
                    taxonomy::TagAssertion {
                        prominence: 1,
                        source: taxonomy::TagSource::Imported,
                        role: taxonomy::TagRole::Primary,
                    },
                )
                .await
                {
                    Ok(_) => tags += 1,
                    Err(error) => {
                        tracing::warn!(%error, tag = %label, "could not tag an imported work")
                    }
                }
            }
            Err(error) => {
                tracing::warn!(%error, tag = %label, "could not create a taxonomy node")
            }
        }
    }

    let actor = Actor {
        account_id: account,
        pseud_id: pseud,
        age_state: AgeState::DeclaredAdult,
        trusted_reviewer: false,
    };
    if let Err(error) = content::publish_work(db, &work, &actor, work.version, None).await {
        tracing::warn!(%error, work_id = %work.id, "FFF work was created but not published");
    }

    Ok(FffImportReport {
        source_key: target.source_key.clone(),
        source_url: target.source_url.clone(),
        work_id: work.id.to_string(),
        units,
        tags,
        skipped: None,
    })
}

/// Execute the `darkhold fff` command.
pub async fn run_cli(db: &Database, config: &Config, args: &FffArgs) -> Result<FffRunSummary> {
    let options = FffOptions::from_args(args, config);
    let mut summary = FffRunSummary::default();

    if let Some(url) = args.url.as_deref() {
        let source = args
            .source
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--url requires --source"))?;
        let account = args
            .account
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--url requires --account"))?;
        let pseud = args
            .pseud
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("--url requires --pseud"))?;
        let pseud = PseudId::from_str(pseud)
            .map_err(|error| anyhow::anyhow!("--pseud is not a pseud id: {error}"))?;

        let bundle = fetch(url, &options).await?;
        let target = FffTarget {
            library_item_id: String::new(),
            account_id: account.to_owned(),
            source_key: source.to_owned(),
            source_work_key: bundle.story_id.clone(),
            source_url: bundle.source_url.clone(),
            work_id: None,
        };
        match import_one(db, config, &target, &bundle, pseud, args.dry_run).await {
            Ok(report) => {
                if args.json {
                    println!("{}", serde_json::to_string(&report)?);
                } else {
                    println!(
                        "{}: {} unit(s), {} tag(s){}",
                        report.source_key,
                        report.units,
                        report.tags,
                        report
                            .skipped
                            .as_deref()
                            .map(|reason| format!(" — {reason}"))
                            .unwrap_or_default()
                    );
                }
                if report.skipped.is_some() {
                    summary.skipped += 1;
                } else {
                    summary.imported += 1;
                }
            }
            Err(error) => {
                summary.failed += 1;
                if args.json {
                    println!(
                        "{}",
                        serde_json::json!({ "error": error.to_string(), "source_url": url })
                    );
                } else {
                    eprintln!("{url}: {error}");
                }
            }
        }
        return Ok(summary);
    }

    if !args.from_db {
        bail!("give --url URL or --from-db");
    }
    let targets = load_backlog(db, args.source.as_deref(), args.limit).await?;
    for (index, target) in targets.iter().enumerate() {
        let pseud = match args.pseud.as_deref() {
            Some(value) => PseudId::from_str(value)
                .map_err(|error| anyhow::anyhow!("--pseud is not a pseud id: {error}"))?,
            None => {
                let id = pseud_for_source(db, &target.account_id, &target.source_key).await?;
                PseudId::from_str(&id)
                    .map_err(|error| anyhow::anyhow!("pseud row is not a pseud id: {error}"))?
            }
        };
        let result = match fetch(&target.source_url, &options).await {
            Ok(bundle) => import_one(db, config, target, &bundle, pseud, args.dry_run).await,
            Err(error) => Err(error),
        };
        match result {
            Ok(report) => {
                if args.json {
                    println!("{}", serde_json::to_string(&report)?);
                } else {
                    println!(
                        "{} {}: {} unit(s), {} tag(s){}",
                        report.source_key,
                        report.source_url,
                        report.units,
                        report.tags,
                        report
                            .skipped
                            .as_deref()
                            .map(|reason| format!(" — {reason}"))
                            .unwrap_or_default()
                    );
                }
                if report.skipped.is_some() {
                    summary.skipped += 1;
                } else {
                    summary.imported += 1;
                }
            }
            Err(error) => {
                summary.failed += 1;
                if args.json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "error": error.to_string(),
                            "source_url": target.source_url,
                        })
                    );
                } else {
                    eprintln!("{}: {error}", target.source_url);
                }
            }
        }
        if index + 1 < targets.len() && args.delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(args.delay_ms)).await;
        }
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundle_parses_and_keeps_chapter_order() {
        let json = r#"{
          "source_url":"https://example.test/works/1",
          "story_id":"1",
          "title":"A Story",
          "chapters":[
            {"title":"One","html":"<p>first</p>"},
            {"title":"Two","html":"<p>second</p>"}
          ]
        }"#;
        let bundle: FffBundle = serde_json::from_str(json).unwrap();
        assert_eq!(bundle.title, "A Story");
        assert_eq!(bundle.chapters[0].title, "One");
        assert_eq!(bundle.chapters[1].html, "<p>second</p>");
    }

    #[test]
    fn defaults_are_safe_for_a_partial_bundle() {
        let json = r#"{"source_url":"u","story_id":"1","title":"T","chapters":[{"title":"c","html":"h"}]}"#;
        let bundle: FffBundle = serde_json::from_str(json).unwrap();
        assert_eq!(bundle.language, "en");
        assert_eq!(bundle.status, "unknown");
        assert!(bundle.tags.is_empty());
    }
}
