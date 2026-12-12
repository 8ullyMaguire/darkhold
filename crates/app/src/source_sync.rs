//! `M67-03` — the periodic walk over external sources.
//!
//! # What this is, and pointedly is not
//!
//! A **discovery pass**, not an import. It reads a listing page, finds work URLs the queue has not seen,
//! and enqueues one `Import` job per work. The import pipeline already knows about robots, credentials,
//! body ceilings, dedupe by `source_work_key` and source health; a sync that fetched and stored works
//! itself would duplicate all of it and drift from it within a milestone.
//!
//! # The four rules it keeps
//!
//! 1. **The site's `robots.txt`, read live, decides.** The catalogue's verdict is the *reviewed* state
//!    from 2026-11-02; the runtime authority is the file. A source that has changed its mind is skipped
//!    and the disagreement is logged — news, not an error.
//! 2. **One listing page per (source, tag, run),** capped at `max_works_per_listing`. A tag with forty
//!    thousand works must not become forty thousand jobs on the first tick.
//! 3. **Nothing is queued twice.** The idempotency key is `syndication:{source}:{work_id}`, so a second
//!    run over the same listing is a no-op — and the summary says "already known" rather than counting
//!    the same works again.
//! 4. **A broken source does not fail the pass.** Each entry is walked independently; one unreachable
//!    archive must not cost the other seven their turn.
//!
//! # Whose account owns a syndicated work
//!
//! The instance account, with one pseud per source (`crates/db/src/syndication.rs`). A reader sees
//! "SquidgeWorld" as the author of a work that came from SquidgeWorld, and the operator's own identity
//! is not borrowed to stand in for an archive.

use std::collections::HashMap;
use time::OffsetDateTime;

use chrono::{DateTime, Utc};
use darkhold_db::{imports, jobs, syndication};
use darkhold_domain::jobs::{JobKind, RetryPolicy};
use darkhold_scrapers::sites::ao3::work_urls_from_tag_page;
use darkhold_scrapers::{safety::SafeFetcher, Bodies, Catalogue, Discovery, FetchClass, SourceKey};

use crate::state::AppState;

/// The idempotency key for one work at one source.
///
/// Derived, never stored: two runs must produce the same key from the same facts, or dedupe is a
/// coincidence.
#[must_use]
pub fn work_key(source_id: &str, work_id: &str) -> String {
    format!("syndication:{source_id}:{work_id}")
}

/// One author reached by the frontier, with the depth that found it.
///
/// Depth is a safety bound, not a quality signal: the seed is depth 0 and three further hops are allowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontierNode {
    pub author_id: String,
    pub depth: u8,
    pub url: String,
}

pub fn author_id_from_url(url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    let Some(position) = trimmed.find("/patreon/user/") else {
        return String::new();
    };
    trimmed[position + "/patreon/user/".len()..]
        .split('/')
        .find(|segment| !segment.is_empty() && segment.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or_default()
        .to_owned()
}

/// Apply the window to a whole listing, returning admitted URLs and the rejected count.
pub fn filter_candidates(
    candidates: Vec<(String, Option<OffsetDateTime>)>,
    now: OffsetDateTime,
    rule: &crate::config::SourceSyncRule,
) -> (Vec<String>, usize) {
    let mut admitted = Vec::new();
    let mut rejected = 0;
    for (url, published) in candidates {
        if is_in_window(published, now, rule) {
            admitted.push(url);
        } else {
            rejected += 1;
        }
    }
    (admitted, rejected)
}

/// Enforce a source's declared freshness window at the candidate boundary.
///
/// `None` means the listing parser gave no date, so the candidate is skipped rather than admitted
/// on guesswork. Both bounds are strict: a post exactly `older_than` old is still too new for a
/// source that asks for *older than* that window. Invalid windows admit nothing.
pub fn is_in_window(
    candidate: Option<OffsetDateTime>,
    now: OffsetDateTime,
    rule: &crate::config::SourceSyncRule,
) -> bool {
    let Some(candidate) = candidate else {
        return false;
    };
    let age = now - candidate;
    if age < time::Duration::ZERO {
        return false;
    }
    if let Some(newer) = rule.newer_than.as_deref() {
        let Ok(window) = crate::config::parse_age_window(newer) else {
            return false;
        };
        if age >= time::Duration::seconds(window.as_secs() as i64) {
            return false;
        }
    }
    let Ok(window) = crate::config::parse_age_window(&rule.older_than) else {
        return false;
    };
    age > time::Duration::seconds(window.as_secs() as i64)
}

/// Breadth-first author walk from the configured seeds.
///
/// `fetch` is injected so the traversal is testable without a network: it receives one author id and
/// returns the ids that author recommends. A failed fetch is an empty neighbourhood for that node —
/// one dead author must not kill the pass. The visit cap includes the seeds.
pub async fn author_frontier<F, Fut>(
    seeds: &[crate::config::AuthorSeed],
    max_depth: u8,
    max_authors: usize,
    mut fetch: F,
) -> Vec<FrontierNode>
where
    F: FnMut(String) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<Vec<String>>>,
{
    use std::collections::VecDeque;

    let mut queue: VecDeque<FrontierNode> = VecDeque::new();
    let mut seen = std::collections::HashSet::new();
    for seed in seeds {
        let author_id = author_id_from_url(&seed.author_url);
        if author_id.is_empty() || !seen.insert(author_id.clone()) {
            continue;
        }
        queue.push_back(FrontierNode {
            author_id,
            depth: 0,
            url: seed.author_url.clone(),
        });
    }

    let mut visited = Vec::new();
    while let Some(node) = queue.pop_front() {
        if visited.len() >= max_authors {
            break;
        }
        visited.push(node.clone());
        if node.depth >= max_depth {
            continue;
        }
        let neighbours = match fetch(node.author_id.clone()).await {
            Ok(ids) => ids,
            Err(error) => {
                tracing::warn!(author = %node.author_id, %error, "the recommendation page could not be read");
                Vec::new()
            }
        };
        for neighbour in neighbours {
            // The Pawchive parser returns full author URLs, not bare ids. Normalise
            // before building the next node so the adapter gets one clean URL.
            let parsed = author_id_from_url(&neighbour);
            let author_id = if parsed.is_empty() { neighbour } else { parsed };
            if author_id.is_empty() || !seen.insert(author_id.clone()) {
                continue;
            }
            queue.push_back(FrontierNode {
                url: format!("https://pawchive.pw/patreon/user/{author_id}"),
                author_id,
                depth: node.depth + 1,
            });
        }
    }
    visited
}

/// Resolve a catalogue's recommendation template against its host.
///
/// The source catalogue records site-relative templates such as
/// `/patreon/user/{id}/recommended`; `SafeFetcher` needs a full URL.
pub fn recommendation_url(host: &str, template: &str, author_id: &str) -> String {
    let path = template.replace("{id}", author_id);
    if path.starts_with("http://") || path.starts_with("https://") {
        path
    } else {
        format!("https://{host}{path}")
    }
}

/// Whether a catalogue discovery shape gives the sync pass anything to walk.
///
/// `AuthorFrontier` builds its work list from the configured seeds instead of a
/// static listing, so an empty `listings` vector is expected for it. Treating
/// that empty vector as "unwalkable" would skip Pawchive before its BFS starts.
pub fn discovery_is_walkable(discovery: &Discovery) -> bool {
    !matches!(discovery, Discovery::None)
}

/// What one pass did, per source.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SourceReport {
    /// The catalogue entry.
    pub source: String,
    /// Works seen on the listing pages.
    pub discovered: usize,
    /// Imports queued this pass.
    pub queued: usize,
    /// Works already in the queue or already imported.
    pub known: usize,
    /// Candidates rejected by the source's declared freshness window.
    pub freshness_skipped: usize,
    /// Why the source was skipped, when it was.
    pub skipped: Option<String>,
}

/// What the whole pass did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Summary {
    /// One report per source the catalogue says may be walked.
    pub sources: Vec<SourceReport>,
}

impl Summary {
    /// The one-line log line. A pass that reports nothing cannot be told from one that did nothing.
    #[must_use]
    pub fn describe(&self) -> String {
        let queued: usize = self.sources.iter().map(|r| r.queued).sum();
        let known: usize = self.sources.iter().map(|r| r.known).sum();
        let seen: usize = self.sources.iter().map(|r| r.discovered).sum();
        let skipped: Vec<&str> = self
            .sources
            .iter()
            .filter(|r| r.skipped.is_some())
            .map(|r| r.source.as_str())
            .collect();
        let stalled: Vec<&str> = self
            .sources
            .iter()
            .filter(|r| r.skipped.is_none() && r.queued == 0 && r.known == 0)
            .map(|r| r.source.as_str())
            .collect();
        format!(
            "syndication: {seen} works seen, {queued} queued, {known} already known, {} skipped by freshness, {} sources skipped{}{}",
            self.sources.iter().map(|r| r.freshness_skipped).sum::<usize>(),
            skipped.len(),
            if skipped.is_empty() {
                String::new()
            } else {
                format!(" ({})", skipped.join(", "))
            },
            if stalled.is_empty() {
                String::new()
            } else {
                format!("; zero progress: {}", stalled.join(", "))
            }
        )
    }

    /// Whether anything was queued.
    #[must_use]
    pub fn queued(&self) -> usize {
        self.sources.iter().map(|r| r.queued).sum()
    }

    /// Whether any walked source saw nothing it could queue or recognise.
    #[must_use]
    pub fn has_zero_progress(&self) -> bool {
        self.sources
            .iter()
            .any(|report| report.skipped.is_none() && report.queued == 0 && report.known == 0)
    }
}

/// The health outcome for one source after a pass.
///
/// A pass that saw a listing but queued nothing and recognised nothing has made no progress. That
/// is the only case that becomes `degraded`; a source whose works were all already known is still
/// healthy, because the idempotency check proves the listing was read. A source that was skipped
/// before a request (no adapter, no discovery) is not healthy either: it has no path.
#[must_use]
pub fn progress_health(report: &SourceReport) -> &'static str {
    if report.queued > 0 || report.known > 0 {
        "healthy"
    } else {
        "degraded"
    }
}

async fn record_report(
    state: &AppState,
    summary: &mut Summary,
    report: SourceReport,
) -> anyhow::Result<()> {
    let health = progress_health(&report);
    if let Err(error) = imports::set_source_health(state.db(), &report.source, health).await {
        // A catalogue entry can be newer than the `sources` table (the AO3-family tag pages are
        // catalogue entries, not adapter keys). The queue work still counts; the next startup's
        // `sync_source_catalogue` is what adds the adapter-key rows. Do not lose the report for it.
        tracing::warn!(
            target: "darkhold::syndication",
            source = %report.source,
            %health,
            %error,
            "source health was not recorded"
        );
    }
    summary.sources.push(report);
    Ok(())
}

/// Run one pass.
pub async fn run(state: &AppState) -> anyhow::Result<Summary> {
    let config = &state.config().syndication;
    let catalogue = Catalogue::bundled()
        .map_err(|error| anyhow::anyhow!("the bundled source catalogue is invalid: {error}"))?;

    let mut summary = Summary::default();
    if !config.enabled {
        // Not an error: a queued job after an operator disabled the feature must finish quietly rather
        // than fail and retry for ever.
        return Ok(summary);
    }
    if config.tags.is_empty() && config.author_seeds.is_empty() {
        tracing::info!(
            target: "darkhold::syndication",
            "syndication is on but names no tags and no author seeds; nothing to walk"
        );
        return Ok(summary);
    }

    let account = syndication::ensure_account(state.db(), &config.account_email).await?;
    let registry = state.registry();

    for entry in catalogue.syncable() {
        let mut report = SourceReport {
            source: entry.id.clone(),
            ..SourceReport::default()
        };

        let Some(adapter_key) = &entry.adapter else {
            report.skipped = Some("the catalogue lists no adapter".to_owned());
            record_report(state, &mut summary, report).await?;
            continue;
        };
        let Ok(adapter) = registry.by_key(&SourceKey::new(adapter_key.clone())) else {
            report.skipped = Some(format!("no adapter `{adapter_key}` in this build"));
            record_report(state, &mut summary, report).await?;
            continue;
        };

        // The instance account needs a pseud per source, created on first use and found afterwards.
        let pseud = syndication::ensure_pseud(state.db(), account, &entry.id, &entry.name).await?;

        // Discovery shapes are per family, and the catalogue says which one each entry has rather than
        // the job guessing: a tag listing (`/tags/{tag}/works`, one per configured tag) or a tagless
        // listing (`/series-ranking/`, walked once per pass).
        let listings: Vec<(String, String)> = match &entry.discovery {
            Discovery::TagPage { .. } => config
                .tags
                .iter()
                .filter_map(|tag| entry.tag_page_url(tag).map(|url| (tag.clone(), url)))
                .collect(),
            Discovery::Listing { .. } => entry
                .listing_url()
                .map(|url| (String::new(), url))
                .into_iter()
                .collect(),
            Discovery::AuthorFrontier { .. } => Vec::new(),
            Discovery::None => Vec::new(),
        };
        if listings.is_empty() && !discovery_is_walkable(&entry.discovery) {
            report.skipped = Some("no discovery shape this build can walk".to_owned());
            record_report(state, &mut summary, report).await?;
            continue;
        }

        let policy = crate::imports::policy_for(adapter, state.config());
        let fetcher = SafeFetcher::new(vec![entry.host.clone()], policy);

        if matches!(entry.discovery, Discovery::AuthorFrontier { .. }) {
            let seeds: Vec<crate::config::AuthorSeed> = config
                .author_seeds
                .iter()
                .filter(|seed| seed.source_id == entry.id)
                .cloned()
                .collect();
            let host = entry.host.clone();
            let recommended_template = match &entry.discovery {
                Discovery::AuthorFrontier {
                    recommended_template,
                } => recommended_template.clone(),
                _ => String::new(),
            };
            let frontier_fetcher = &fetcher;
            let nodes = author_frontier(
                &seeds,
                3,
                config.max_works_per_listing.max(1),
                |author_id| {
                    let template = recommended_template.clone();
                    let host = host.clone();
                    async move {
                        let recommendation_url = recommendation_url(&host, &template, &author_id);
                        let fetched = frontier_fetcher
                            .get_declared(&recommendation_url, FetchClass::Metadata)
                            .await
                            .map_err(|error| anyhow::anyhow!(error.to_string()))?;
                        Ok(darkhold_scrapers::sites::pawchive::similar_creator_urls(
                            &fetched.body,
                        ))
                    }
                },
            )
            .await;
            report.discovered += nodes.len();

            for node in nodes {
                let Ok(author_url) = url::Url::parse(&node.url) else {
                    continue;
                };
                let story_urls = match adapter
                    .list_author_works_dated(&fetcher, &author_url, None)
                    .await
                {
                    Ok(urls) => urls,
                    Err(error) => {
                        tracing::warn!(
                            target: "darkhold::syndication",
                            author = %node.author_id,
                            %error,
                            "the author's story list could not be read"
                        );
                        continue;
                    }
                };
                let rule = config.rule_for(&entry.id);
                let (admitted, rejected) =
                    filter_candidates(story_urls, OffsetDateTime::now_utc(), &rule);
                report.freshness_skipped += rejected;
                for url in admitted.into_iter().take(config.max_works_per_listing) {
                    let slug = url::Url::parse(&url)
                        .ok()
                        .and_then(|parsed| {
                            parsed
                                .query_pairs()
                                .find(|(key, _)| key == "story")
                                .map(|(_, value)| value.into_owned())
                        })
                        .unwrap_or_default();
                    if slug.is_empty() {
                        continue;
                    }
                    let work_id = format!("{}:{}", node.author_id, slug);
                    let key = work_key(&entry.id, &work_id);
                    if jobs::exists_by_idempotency_key(state.db(), &key).await? {
                        report.known += 1;
                        continue;
                    }
                    let import_id = darkhold_domain::ImportJobId::new().to_string();
                    let job_id = jobs::enqueue(
                        state.db(),
                        JobKind::Import,
                        &serde_json::json!({ "import_job_id": import_id, "body_policy": "skip" })
                            .to_string(),
                        Some(&key),
                        Some(account),
                        0,
                        &RetryPolicy::default(),
                    )
                    .await?;
                    imports::create_import_job(
                        state.db(),
                        &import_id,
                        &job_id.to_string(),
                        &account.to_string(),
                        &pseud.to_string(),
                        &entry.id,
                        &url,
                        "library",
                        false,
                    )
                    .await?;
                    report.queued += 1;
                }
            }
            record_report(state, &mut summary, report).await?;
            continue;
        }

        for (tag, url) in listings {
            let fetched = match fetcher.get_declared(&url, FetchClass::Metadata).await {
                Ok(fetched) => fetched,
                Err(error) => {
                    // One listing that will not load costs this tag, not the pass.
                    tracing::warn!(
                        target: "darkhold::syndication",
                        source = %entry.id, tag = %tag, %error,
                        "the listing page could not be read"
                    );
                    report.skipped = Some(format!("{tag}: {error}"));
                    continue;
                }
            };

            let urls = match &entry.discovery {
                Discovery::Listing { .. } => {
                    darkhold_scrapers::sites::scribblehub::ScribbleHub::stories_from_listing(
                        &entry.host,
                        &fetched.body,
                    )
                }
                // The tag-page shape is the AO3-software family's, and `{tag}` in the template is the
                // reason: a different family with a tag browse needs its own extractor, not this one.
                _ => work_urls_from_tag_page(&entry.host, &fetched.body),
            };
            report.discovered += urls.len();

            for url in urls.into_iter().take(config.max_works_per_listing) {
                let work_id = url.rsplit('/').next().unwrap_or_default().to_owned();
                if work_id.is_empty() {
                    continue;
                }
                let key = work_key(&entry.id, &work_id);
                if jobs::exists_by_idempotency_key(state.db(), &key).await? {
                    report.known += 1;
                    continue;
                }

                // Order matters, and for the reason the route spells out: the import's id exists before
                // the queue row that names it, so no worker can claim a job pointing at nothing.
                let import_id = darkhold_domain::ImportJobId::new().to_string();
                let job_id = jobs::enqueue(
                    state.db(),
                    JobKind::Import,
                    &serde_json::json!({ "import_job_id": import_id, "body_policy": "skip" })
                        .to_string(),
                    Some(&key),
                    Some(account),
                    0,
                    &RetryPolicy::default(),
                )
                .await?;
                imports::create_import_job(
                    state.db(),
                    &import_id,
                    &job_id.to_string(),
                    &account.to_string(),
                    &pseud.to_string(),
                    &entry.id,
                    &url,
                    "library",
                    false,
                )
                .await?;
                report.queued += 1;
            }
        }

        record_report(state, &mut summary, report).await?;
    }

    Ok(summary)
}

/// Enqueue a pass when one is due.
///
/// Called from the worker's maintenance sweep, which runs far more often than the interval. The
/// idempotency key is the **scheduled hour**, not the tick: two workers sweeping at the same second both
/// try to enqueue and exactly one row lands, which is the whole reason the key is not `now`.
pub async fn enqueue_if_due(state: &AppState) -> anyhow::Result<bool> {
    let config = &state.config().syndication;
    if !config.enabled || (config.tags.is_empty() && config.author_seeds.is_empty()) {
        return Ok(false);
    }

    // Bucket the clock into interval-sized windows since the epoch, so the key is stable for the whole
    // window and changes when the next one starts.
    let interval = config.interval().as_secs().max(3600);
    let now = Utc::now().timestamp().max(0) as u64;
    let bucket = now / interval;
    let key = format!("source_sync:{bucket}");

    if jobs::exists_by_idempotency_key(state.db(), &key).await? {
        return Ok(false);
    }

    jobs::enqueue(
        state.db(),
        JobKind::SourceSync,
        "{}",
        Some(&key),
        None,
        0,
        &RetryPolicy::default(),
    )
    .await?;
    Ok(true)
}

/// The next time a pass becomes due, for an operator's status line.
#[must_use]
pub fn next_due(
    config: &crate::config::SyndicationConfig,
    last: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    if !config.enabled {
        return None;
    }
    let interval = chrono::Duration::from_std(config.interval()).ok()?;
    Some(last.map_or_else(Utc::now, |last| last + interval))
}

/// The catalogue, for a status screen. Cheap enough to rebuild per request: it is 13 KB of JSON.
#[must_use]
pub fn catalogue() -> Option<Catalogue> {
    Catalogue::bundled().ok()
}

/// A source's bodies policy, by host — the question a reader asks before pasting a URL.
#[must_use]
pub fn bodies_for_host(host: &str) -> Option<Bodies> {
    catalogue().and_then(|catalogue| catalogue.by_host(host).map(|entry| entry.bodies))
}

/// Per-source counts, keyed by source id, for a status screen.
#[must_use]
pub fn by_source(summary: &Summary) -> HashMap<String, SourceReport> {
    summary
        .sources
        .iter()
        .map(|report| (report.source.clone(), report.clone()))
        .collect()
}

/// Record every adapter this build carries in the `sources` catalogue.
///
/// `imports::upsert_source`'s doc comment has always said it is "called at startup for every registered adapter, so the
/// catalogue a reader sees cannot drift from the adapters the binary actually has". Nothing called it. The table was
/// whatever a migration had seeded, which means a deploy that added an adapter showed a source nobody could choose and a
/// deploy that removed one left a row pointing at an adapter that no longer exists.
///
/// Two things this deliberately does not do. It does not touch `enabled`: a paused source stays paused across a deploy,
/// which is the half of `upsert_source`'s contract that keeps an operator's decision from being undone by a restart. And
/// it does not fail the boot: a source that cannot be written is logged and skipped, because taking the server down over
/// one catalogue row would be a worse trade than a stale row.
pub async fn sync_source_catalogue(state: &AppState) -> usize {
    let build = crate::version::build_id();
    let mut written = 0;
    for entry in state.registry().catalogue() {
        let capabilities = match serde_json::to_string(&entry.capabilities) {
            Ok(json) => json,
            Err(error) => {
                tracing::warn!(%error, key = %entry.key, "could not serialise a source's capabilities");
                continue;
            }
        };
        // The adapter version is the build that carries the adapter. A source's capabilities are the parser's, and the
        // parser ships with the binary, so "which build wrote this row" is the only version string that means anything.
        match imports::upsert_source(
            state.db(),
            entry.key.as_str(),
            &entry.display_name,
            &build,
            &capabilities,
        )
        .await
        {
            Ok(()) => written += 1,
            Err(error) => {
                tracing::warn!(%error, key = %entry.key, "could not record a source in the catalogue");
            }
        }
    }
    tracing::info!(
        sources = written,
        "source catalogue recorded from the adapter registry"
    );
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_derived_from_the_source_and_the_work_and_nothing_else() {
        // Two runs over the same listing must produce the same key, or dedupe is a coincidence.
        assert_eq!(
            work_key("squidgeworld", "104447"),
            work_key("squidgeworld", "104447")
        );
        assert_ne!(
            work_key("squidgeworld", "104447"),
            work_key("adastra", "104447")
        );
        assert_ne!(
            work_key("squidgeworld", "104447"),
            work_key("squidgeworld", "104448")
        );
    }

    #[test]
    fn a_pass_with_nothing_to_say_still_says_it() {
        let summary = Summary {
            sources: vec![SourceReport {
                source: "squidgeworld".to_owned(),
                discovered: 25,
                queued: 3,
                known: 22,
                freshness_skipped: 4,
                skipped: None,
            }],
        };
        let line = summary.describe();
        assert!(line.contains("25 works seen"), "{line}");
        assert!(line.contains("3 queued"), "{line}");
        assert!(line.contains("22 already known"), "{line}");
        assert!(line.contains("4 skipped by freshness"), "{line}");
        assert_eq!(summary.queued(), 3);
    }

    #[test]
    fn a_skipped_source_is_named_in_the_log_line() {
        let summary = Summary {
            sources: vec![SourceReport {
                source: "fanfictionlol".to_owned(),
                skipped: Some("robots.txt now disallows /tags/".to_owned()),
                ..SourceReport::default()
            }],
        };
        assert!(
            summary.describe().contains("fanfictionlol"),
            "{}",
            summary.describe()
        );
    }

    #[test]
    fn zero_progress_is_degraded_but_already_known_is_healthy() {
        let empty = SourceReport {
            source: "spacebattles".to_owned(),
            ..SourceReport::default()
        };
        assert_eq!(progress_health(&empty), "degraded");

        let recognised = SourceReport {
            source: "spacebattles".to_owned(),
            known: 7,
            ..SourceReport::default()
        };
        assert_eq!(progress_health(&recognised), "healthy");

        let queued = SourceReport {
            source: "spacebattles".to_owned(),
            queued: 1,
            ..SourceReport::default()
        };
        assert_eq!(progress_health(&queued), "healthy");
    }

    #[test]
    fn the_catalogue_answers_what_may_be_read_from_a_host() {
        assert_eq!(bodies_for_host("squidgeworld.org"), Some(Bodies::Allowed));
        assert_eq!(
            bodies_for_host("www.squidgeworld.org"),
            Some(Bodies::Allowed)
        );
        assert_eq!(bodies_for_host("fanfiktion.de"), Some(Bodies::Blocked));
        assert_eq!(bodies_for_host("example.invalid"), None);
    }
}
