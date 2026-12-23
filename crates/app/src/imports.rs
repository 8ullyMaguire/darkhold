//! The import service: one queued import, carried out (spec §11.3, §11.4).
//!
//! This is where a reader's request becomes a library item. It is deliberately
//! the only place that knows the whole sequence, because the sequence is a
//! policy decision and policies belong in one place:
//!
//! 1. the source must exist and be switched on, checked *before* anything is
//!    fetched, so a paused source costs no requests at all;
//! 2. the credential must exist and not be expired, also checked before any
//!    fetch, so a stale login is a message rather than a half-written item;
//! 3. preview, so the plan can be reported before a single unit is stored;
//! 4. fetch and store unit by unit, checking for cancellation between
//!    units and skipping what a previous attempt already stored;
//! 5. upsert the library item and write the report.
//!
//! Every step that can fail returns [`HandlerError`], so the queue's own retry
//! policy decides what happens next: a source that timed out is transient, a
//! work that no longer exists is fatal, and neither needs a second mechanism.
//!
//! # What is deliberately not here
//!
//! Nothing in this module parses HTML. The adapter does that and returns
//! sanitised units, so a change to a site's markup never reaches this file,
//! and the retry, resume and reporting rules never depend on a site's shape
//! (spec §11.1).

use anyhow::Result;
use darkhold_db::content::{self, RevisionInput};
use darkhold_db::storage::BlobStore;
use darkhold_db::{imports, jobs};
use darkhold_domain::document::Document;
use darkhold_domain::exports::html_to_text;
use darkhold_domain::imports::{plan_import, ImportPlan, ImportedWork, UnitChange, UnitIdentity};
use darkhold_domain::policy::{Actor, AgeState};
use darkhold_domain::{AccountId, JobId, PseudId};
use darkhold_scrapers::registry::Registry;
use darkhold_scrapers::sanitize::sanitize_fragment;
use darkhold_scrapers::{
    Credentials, FetchPolicy, Fetcher, SafeFetcher, SourceAdapter, SourceKey, SourceWork,
};
use std::str::FromStr;

use crate::config::{Config, RunScope};

/// The fetch policy for one source, as this instance builds it.
///
/// The adapter's capabilities set the politeness floor; the instance's import
/// settings add what it is willing to run when the source refuses a plain
/// request. Built here rather than at each call site so that a fetch path added
/// later cannot arrive without the escalation settings attached — a preview that
/// quietly did not escalate would fail on exactly the sources the import could
/// read, which is the kind of difference nobody notices until a reader reports
/// it.
pub fn policy_for(adapter: &dyn SourceAdapter, config: &Config) -> FetchPolicy {
    policy_for_in(adapter, config, None)
}

/// The fetch policy for a run of `source_key`, with that run's overrides applied.
///
/// The one way a run builds a policy. `run()` calls this rather than pairing
/// `policy_for_in` with a scope it built itself, because that pairing is
/// exactly where a dropped scope hides: both halves are correct, the call site
/// is wrong, and nothing fails. Taking the source key here means a run cannot
/// fetch under a posture that its own overrides do not describe.
pub fn run_policy(adapter: &dyn SourceAdapter, config: &Config, source_key: &str) -> FetchPolicy {
    let scope = run_scope_for(config, source_key);
    policy_for_in(adapter, config, Some(&scope))
}

/// The temporary overrides in force for a run of `source_key`.
///
/// Extracted from `run()` because the selection has rules worth testing and
/// `run()` is not testable at that level: which overrides are granted, to
/// which source, and which are not granted at all. While this was inline in
/// `run()`, two mutations survived — dropping the scope entirely, and inverting
/// the `persistent` check — because nothing outside `run()` could reach the
/// decision. A rule that only the largest function in the file can exercise is
/// a rule that is not tested.
///
/// A `persistent: false` override is the operator saying "this source, this
/// time". It reaches the run through the FILE — `posture_for_source` already
/// returns it for every lookup, inside a run or not — and the scope exists for
/// grants that come from somewhere ELSE: a caller that has to unblock one fetch
/// part-way through a run it has already started.
///
/// An earlier version had this function re-grant the file's `persistent: false`
/// entries. That was dead weight, and provably so: the file's answer and the
/// grant's answer were the same posture for the same source, so
/// `narrowest(run, file)` returned the same value either way. Mutation F4 —
/// deleting the scope from `run_policy` — stayed green, because the scope
/// genuinely could not change any outcome. A second path to an answer that the
/// first path already gives is not redundancy, it is a second answer, and it
/// costs a test to try to pin down.
///
/// So the split is: the file says what a source runs under (permanently or for
/// the next run, per `persistent`), and a `RunScope` carries only what a caller
/// decided mid-run. Both are narrowed to the file's posture on read, so neither
/// can widen anything.
pub fn run_scope_for(config: &Config, source_key: &str) -> RunScope {
    // Nothing is granted from the file: `posture_for_source` already returns a
    // `persistent: false` override for every lookup, so a grant here would be a
    // second copy of an answer that is already correct. The scope is the channel
    // for grants that come from somewhere else, and today no caller in this
    // crate needs one — so the ordinary run's scope is empty and a caller that
    // does need to unblock a fetch mid-run builds its own `RunScope` and passes
    // it to `policy_for_in`.
    let _ = (config, source_key);
    RunScope::none()
}

/// The fetch policy for one source, given a run that may be holding temporary
/// overrides of its own.
///
/// The two-argument form is what an ad-hoc request (a preview, a probe, a
/// connectivity check) should call: there is no run, so there is nothing a
/// run-scoped override could legitimately apply to. `run()` passes
/// `Some(&scope)`. Keeping both, rather than defaulting the parameter, is
/// deliberate — a default argument would let a future call site pick up run
/// overrides by accident, and an ad-hoc fetch silently inheriting one run's
/// grant is precisely the leak `RunScope` exists to prevent.
pub fn policy_for_in(
    adapter: &dyn SourceAdapter,
    config: &Config,
    run: Option<&RunScope>,
) -> FetchPolicy {
    let mut policy = FetchPolicy::for_source(adapter.capabilities());
    policy.unblock = config.imports.unblock_for(adapter);
    // The instance's answer to the source's own `robots.txt`, applied here so
    // every import path — preview, unit fetch, update check — gets the same
    // one. Defaults to compliance; see `ImportsConfig::resolved_robots_posture`.
    //
    // The posture is the field the fetcher reads, so it is set here rather than
    // leaving `honour_robots` to be consulted at the point of use. Two fields
    // that both look authoritative and disagree is the shape this change
    // exists to remove.
    // Per source, not per instance: an override for this adapter's key narrows
    // what this fetch may do, and the narrowing was already checked against the
    // instance posture at config load. Read through `posture_for_source` rather
    // than the instance posture directly, so an adapter cannot be exempt from an
    // operator's setting by being on a code path that forgot to ask.
    policy.robots_posture = config
        .imports
        .posture_for_source_in(adapter.key().as_str(), run);
    // Kept in step with the posture so a caller that still reads the
    // compatibility field sees the same answer rather than the raw config
    // value, which may have been overridden by a deliberate posture.
    //
    // The question this answers is "does this policy override the rules?", so
    // the bool is true for exactly the permissive posture. An earlier version
    // asked "is the posture permissive?" and assigned that instead, which set
    // the field to the answer to its own question — so the compatibility field
    // read `false` on a strict instance and `true` on a permissive one, and
    // the existing test that asserts it caught the inversion. The posture, not
    // the bool, is what the fetcher reads, so nothing was crawling the wrong
    // way; a reader of the deprecated field was simply being told the opposite
    // of the truth.
    policy.honour_robots = !matches!(
        policy.robots_posture,
        darkhold_scrapers::robots::RobotsPosture::Permissive
    );
    policy
}
use serde_json::{json, Value};
use time::OffsetDateTime;

use crate::state::AppState;
use crate::worker::HandlerError;

/// Where the import job's id lives in the queue payload.
pub const PAYLOAD_IMPORT_JOB_ID: &str = "import_job_id";

/// Where an operator-selected body policy lives in the queue payload.
///
/// Discovery enqueues `skip`; the private taste archive enqueues `store`.
/// Anything else inherits the instance retention policy.
pub const PAYLOAD_BODY_POLICY: &str = "body_policy";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyPolicy {
    Inherit,
    Skip,
    Store,
}

pub fn body_policy_from(payload: &Value) -> BodyPolicy {
    match payload.get(PAYLOAD_BODY_POLICY).and_then(Value::as_str) {
        Some("skip") => BodyPolicy::Skip,
        Some("store") => BodyPolicy::Store,
        _ => BodyPolicy::Inherit,
    }
}

/// The owner type recorded in `content_references` for a stored unit.
///
/// A constant because it is a foreign key in all but name: the blob collector
/// asks `content_references` whether a checksum is still wanted, and a typo here
/// would make every imported unit look unreferenced and quietly deletable.
pub const UNIT_OWNER_TYPE: &str = "library_item_unit";

/// The header a credential is carried in, absent a source-specific choice.
///
/// A header rather than a query parameter, because query strings end up in
/// access logs, in `Referer` and in error messages, and a credential that leaks
/// into any of those has to be replaced rather than apologised for.
pub const CREDENTIAL_HEADER: &str = "Authorization";

/// How much of the progress bar the preview owns, in permille.
const PREVIEW_PERMILLE: i64 = 50;

/// Turn any error that is not a decision into a retryable one.
///
/// The distinction that matters for the queue is not "database or network" but
/// "would trying again help". A database that is briefly unavailable would; a
/// work that does not exist would not, and says so itself.
fn transient(error: impl std::fmt::Display) -> HandlerError {
    HandlerError::Transient(error.to_string())
}

/// A failure the import has already explained, ready to be recorded.
fn fatal(message: impl Into<String>) -> HandlerError {
    HandlerError::Fatal(message.into())
}

/// M69-04: is this work tombstoned, and only if the instance turned tombstones on?
///
/// The switch is read here rather than at the route because this is the place a refusal happens: an instance with
/// `[discovery] work_tombstones` off must import exactly what it imported before the feature existed, even if somebody
/// filed a row by hand.
async fn tombstones_enabled(
    state: &AppState,
    title: &str,
    author: &str,
    now: &str,
) -> Result<Option<darkhold_db::tombstones::Refusal>, HandlerError> {
    if !state.config().discovery.work_tombstones {
        return Ok(None);
    }
    darkhold_db::tombstones::refuse(state.db(), title, author, None, now)
        .await
        .map_err(transient)
}

/// Recompute the source catalogue's health from the import history (spec §11.8).
///
/// Called by the worker after every import attempt and by an operator route on
/// demand. It sweeps *every* source rather than the one just touched, for two
/// reasons: the answer for a source nobody has tried is "no change", so the
/// extra work is one aggregate query, and a sweep that only looked at the source
/// that happened to run would never notice a source that has stopped being used
/// at all — which is precisely the source an operator wants to hear about.
///
/// The job id is taken rather than the source key because it is what the queue
/// has, and because a job whose import row has vanished has nothing to
/// attribute: that case returns empty rather than sweeping on a phantom.
///
/// # Errors
/// A database failure. The caller decides what that means: the worker logs it
/// and keeps the import's own outcome, because a health row is not worth
/// retrying a work that was fetched correctly.
pub async fn settle_source_health(
    state: &AppState,
    import_job_id: &str,
) -> Result<Vec<imports::SourceHealthChange>> {
    let Some(job) = imports::get_import_job(state.db(), import_job_id).await? else {
        return Ok(Vec::new());
    };
    // The library item keeps its historical short key (`sb`, `sv`, `qq`) so a
    // materialised backlog row stays the same row. The health row is keyed by
    // the adapter, so an import that completed under an alias would otherwise
    // leave `spacebattles` at `unknown` for ever.
    let adapter_key = darkhold_scrapers::sources::adapter_key_for(&job.source_key);
    if adapter_key != job.source_key {
        let health = if job.state == "completed" {
            "healthy"
        } else {
            "degraded"
        };
        imports::set_source_health(state.db(), adapter_key, health).await?;
    }
    imports::recompute_source_health(state.db(), imports::HEALTH_WINDOW_DAYS).await
}

/// Carry out one queued import.
///
/// # Errors
/// Returns the failure the queue should act on: transient for anything that
/// might work next time, fatal for the decisions a retry cannot change.
pub async fn run(
    state: &AppState,
    registry: &Registry,
    job: JobId,
    payload: &Value,
) -> Result<(), HandlerError> {
    let body_policy = body_policy_from(payload);
    let import_job_id = payload
        .get(PAYLOAD_IMPORT_JOB_ID)
        .and_then(Value::as_str)
        .ok_or_else(|| {
            fatal(format!(
                "an import payload must carry {PAYLOAD_IMPORT_JOB_ID}"
            ))
        })?;

    let row = imports::get_import_job(state.db(), import_job_id)
        .await
        .map_err(transient)?
        .ok_or_else(|| fatal(format!("import {import_job_id} no longer exists")))?;

    // A bundle names no adapter. Its archive was verified and stored by `POST /imports/bundle`, and this worker reads the
    // same bytes back — so the branch is here, before the registry is consulted, rather than a fake adapter that would
    // have to pretend to fetch something it already holds.
    if row.source_key == BUNDLE_SOURCE_KEY {
        return process_bundle(state, &row, import_job_id).await;
    }

    let adapter_key = darkhold_scrapers::sources::adapter_key_for(&row.source_key).to_owned();
    let source_key = SourceKey::new(adapter_key.clone());
    let adapter = registry.by_key(&source_key).map_err(|error| {
        fatal(format!(
            "no adapter for source {:?} (resolved to {adapter_key:?}): {error}",
            row.source_key
        ))
    })?;

    // Rule 1: a source that is switched off costs no requests. The check is
    // first, and the message names the reason, because "the import failed" with
    // no explanation is what makes an operator look in the wrong place.
    let source = imports::find_source(state.db(), &adapter_key)
        .await
        .map_err(transient)?;
    if let Some(source) = &source {
        if !source.enabled {
            let reason = source
                .disabled_reason
                .clone()
                .unwrap_or_else(|| "no reason was recorded".to_owned());
            imports::set_import_state(
                state.db(),
                import_job_id,
                "failed",
                None,
                Some(&json!({ "error": "source_disabled", "source": row.source_key, "reason": reason }).to_string()),
            )
            .await
            .map_err(transient)?;
            return Err(fatal(format!(
                "the {:?} source is paused: {reason}",
                row.source_key
            )));
        }
    }

    // Rule 2: a credential that cannot be used is reported before anything is
    // fetched, so the reader finds out by reading a message and not by finding
    // half an item in their library.
    let credentials = match resolve_credentials(state, &row, adapter).await? {
        CredentialOutcome::NotNeeded => None,
        CredentialOutcome::Ready(credentials) => Some(credentials),
        CredentialOutcome::Missing => {
            let message = format!(
                "the {:?} source needs a saved credential; add one and start the import again",
                row.source_key
            );
            fail_import(state, import_job_id, "credential_missing", &message).await?;
            return Err(fatal(message));
        }
        CredentialOutcome::Expired(at) => {
            let message = format!(
                "the saved {:?} credential expired on {at}; replace it and start the import again",
                row.source_key
            );
            fail_import(state, import_job_id, "credential_expired", &message).await?;
            return Err(fatal(message));
        }
        CredentialOutcome::Refused(message) => {
            // `credential_refused`, not `credential_expired`: the three causes
            // have three different fixes and an operator reading the import row
            // has to be able to tell them apart. `fatal` and not a retry,
            // because retrying sends the same credential the policy just refused.
            fail_import(state, import_job_id, "credential_refused", &message).await?;
            return Err(fatal(message));
        }
    };

    // The run's temporary overrides, gathered once and dropped when this
    // function returns. Nothing to clean up: the value goes out of scope with
    // the run, which is the whole of the expiry mechanism (see `RunScope`).
    // `run_policy`, not `policy_for` + a scope built by hand. This call site was
    // the last place that could forget the scope, and a mutation that dropped it
    // (`Some(&run_scope)` -> `None`) survived the whole suite, because no test
    // runs `run()`. Collapsing the pair into one function that cannot be called
    // without a scope means the omission is no longer expressible here: a
    // mutation can only break the function's body, which the unit tests reach.
    let policy = run_policy(adapter, state.config(), &row.source_key);
    let mut fetcher = SafeFetcher::new(adapter.hosts(), policy);
    let mut credentialed = false;
    if let Some(credentials) = &credentials {
        if !credentials.secret.is_empty() {
            credentialed = true;
            // The header goes to the source's own host and to nothing a
            // redirect leads to; the fetcher enforces both halves.
            let host = adapter.hosts().into_iter().next().unwrap_or_default();
            fetcher = fetcher
                .with_credential_header(host, CREDENTIAL_HEADER, &credentials.secret)
                .map_err(|error| fatal(format!("the saved credential cannot be sent: {error}")))?;
        }
    }

    // Reads are filed under the source and under *who* they were made as. A
    // page fetched with a reader's credential is a different resource from the
    // same URL fetched anonymously, and serving one for the other would hand
    // somebody gated content — so the scope is part of the cache key rather
    // than a detail of the fetch (spec §10.4).
    let scope = if credentialed && !row.pseud_id.is_empty() {
        row.pseud_id.clone()
    } else {
        crate::revisions::PUBLIC_SCOPE.to_owned()
    };
    let adapter_version = source
        .as_ref()
        .map_or("0", |record| record.adapter_version.as_str())
        .to_owned();
    let fetcher = crate::revisions::CachingFetcher::new(
        fetcher,
        state.db(),
        state.config().storage.root.clone(),
        &row.source_key,
        &adapter_version,
        &scope,
        state.config().revisions.ttl_secs,
    );

    // Rule 3: preview first, so the plan is a fact before any body is stored.
    let url = row
        .source_url
        .parse::<url::Url>()
        .map_err(|error| fatal(format!("the stored source url is not a url: {error}")))?;
    imports::set_import_state(state.db(), import_job_id, "running", None, None)
        .await
        .map_err(transient)?;

    // A preview that fails is where a vanished origin is DETECTED: the source
    // answered, and its answer is that the work is not there or may not be
    // served. `classify` has already decided whether that is fatal (it is, for
    // both) and has produced the human sentence; what was missing is the record
    // that lets anything later ask "which works is this instance past saving?".
    //
    // Before this, a `not_found` or `withheld` propagated out of `run` and left
    // `import_jobs.state` at `running` — an import that is neither queued for a
    // retry nor recorded as failed, which is the one state the schema's
    // vocabulary has no word for. §11.15's `works_past_saving` needs a recorded
    // answer here, and a work whose origin has vanished is precisely the case
    // the count is about.
    //
    // The code is the *class*, not the message. `classify`'s message is prose
    // that may be reworded; the code is what the count reads, so it has to be a
    // stable word rather than a substring of a sentence. `not_found` and
    // `withheld` are the two that mean the work is GONE; a rate limit or a
    // network fault is transient and is left for the queue to retry.
    let work = match adapter
        .preview(&fetcher, &url, credentials.as_deref())
        .await
    {
        Ok(work) => work,
        Err(error) => {
            // Matched on the TYPED error, not on the rendered sentence. A
            // substring test over `classify`'s message would break the day
            // somebody rewords the prose, and the reworded build would
            // silently stop recording vanished origins — the count would go to
            // zero and look like good news.
            if let Some(code) = origin_gone_code(&error) {
                let classified = classify(error, &row.source_key);
                if let Err(record_error) =
                    fail_import(state, import_job_id, code, &classified.message()).await
                {
                    tracing::warn!(
                        %record_error,
                        "the source reported the work as gone and the import could not \
                         be marked failed"
                    );
                }
                return Err(classified);
            }
            return Err(classify(error, &row.source_key));
        }
    };

    // The planner compares the source's view against what is already held, so a
    // re-import reports what changed rather than importing blind. A missing item
    // is `None`, which is a creation — not an empty item, which would read as an
    // update that dropped every unit.
    let existing_item = imports::find_library_item(
        state.db(),
        &row.account_id,
        &row.source_key,
        &work.source_work_key,
    )
    .await
    .map_err(transient)?;
    let existing_units = imports::previous_units_for(
        state.db(),
        &row.account_id,
        &row.source_key,
        &work.source_work_key,
    )
    .await
    .map_err(transient)?;

    let held = existing_item.as_ref().map(|item| ImportedWork {
        title: item.title.clone(),
        author_text: item.author_text.clone(),
        units: existing_units
            .clone()
            .unwrap_or_default()
            .iter()
            .map(to_identity)
            .collect(),
        word_count: None,
    });
    let plan = plan_import(
        held.as_ref(),
        &ImportedWork {
            title: work.title.clone(),
            author_text: work.author_text.clone(),
            units: work.units.iter().map(to_identity_ref).collect(),
            word_count: None,
        },
    );

    progress(
        state,
        job,
        PREVIEW_PERMILLE,
        Some(work.source_work_key.as_str()),
    )
    .await?;

    if row.dry_run {
        // A dry run reports and stops. Nothing has been written but the report,
        // which is the promise `POST /imports/preview` makes.
        finish(
            state,
            &row,
            import_job_id,
            "completed",
            &report(&plan, &[], true),
        )
        .await?;
        return Ok(());
    }

    // The item exists before its units so that the blobs have an owner to be
    // referenced by, and so a cancelled import leaves a readable stub rather
    // than orphaned content.
    // M69-04: a taken-down work does not come back through this door. The check is before the item is written, so a refused
    // import leaves nothing behind, and it is keyed by identity (title, author, language) rather than by URL — a re-import
    // from a mirror is the same work, and that is exactly the case a takedown exists to stop.
    //
    // This is a **permanent** failure, not a retryable one: the queue must not keep asking. The report cites the tombstone by
    // id, the reason it was filed, and when, because "import refused" with no citation is a support ticket.
    let tombstone_now = darkhold_db::identity::now_rfc3339();
    if let Some(refusal) =
        tombstones_enabled(state, &work.title, &work.author_text, &tombstone_now).await?
    {
        let message = format!(
            "\"{}\" is taken down (tombstone {}, filed {} for: {}); the import was refused and will not be retried",
            work.title, refusal.tombstone, refusal.filed_at, refusal.reason
        );
        fail_import(state, import_job_id, "tombstoned", &message).await?;
        return Ok(());
    }

    // M69-23: the source's intake policy decides what may be written without a person, and what waits for one.
    //
    // Two conditions, and the order matters. `is_configured` first: `{}` is what every source carries until an operator writes a
    // policy, and a source nobody configured must import exactly as it did before this feature existed — consulting `decide`
    // unconditionally would hold every arrival on the instance, which is a worse failure than not having the feature.
    //
    // Then the decision itself. A refusal writes the arrival and the sentence that judged it into `import_intake_queue` and finishes
    // the job `completed` with a report naming the queue — `completed` and not `failed`, because nothing went wrong and the retry
    // after a policy change must be allowed; and not `paused`, because there is no resume route and a paused job would strand the
    // work (a second import of the same URL is refused while a live job exists).
    let policy_document = darkhold_db::imports::intake_policy(state.db(), &row.source_key)
        .await
        .map_err(transient)?;
    let policy: darkhold_domain::intake::IntakePolicy =
        serde_json::from_str(policy_document.as_deref().unwrap_or("{}")).unwrap_or_default();
    if policy.is_configured() {
        let candidate = intake_candidate(&work);
        let decision = darkhold_domain::intake::decide(&policy, &candidate);
        if !decision.brings_in() {
            let candidate_json = serde_json::to_string(&candidate).unwrap_or_default();
            darkhold_db::imports::queue_intake(
                state.db(),
                &row.account_id,
                &row.source_key,
                &work.source_work_key,
                &candidate_json,
                &decision.describe(),
                &work.source_url,
            )
            .await
            .map_err(transient)?;
            let held = json!({
                "intake": { "queued": true, "decision": decision.describe() },
                "work": work.title,
                "source": row.source_key,
            })
            .to_string();
            finish(state, &row, import_job_id, "completed", &held).await?;
            return Ok(());
        }
    }

    let item_id = row
        .library_item_id
        .clone()
        .unwrap_or_else(|| darkhold_domain::LibraryItemId::new().to_string());
    let body_audience = state
        .config()
        .syndication
        .rule_for(&row.source_key)
        .body_audience;
    let mut input = library_input(&work, &row, &body_audience);
    let effective_source_work_key = if row.source_key == "pawchive" {
        let key = imports::pawchive_work_key(&work.title, &work.author_text);
        let existing =
            imports::find_library_item_by_source_key(state.db(), &row.account_id, "pawchive", &key)
                .await
                .map_err(transient)?;
        input.provenance_json = provenance_with_sources(
            existing.as_ref().map(|item| item.provenance_json.as_str()),
            &input.provenance_json,
            &key,
            &row.source_url,
        );
        key
    } else {
        work.source_work_key.clone()
    };
    let item = imports::upsert_library_item(
        state.db(),
        &row.account_id,
        &row.source_key,
        &effective_source_work_key,
        &input,
    )
    .await
    .map_err(transient)?;
    imports::set_import_state(state.db(), import_job_id, "running", Some(&item.id), None)
        .await
        .map_err(transient)?;

    let source = SourceFetch {
        registry,
        fetcher: &fetcher,
        credentials: credentials.as_deref(),
        work: &work,
    };
    // §11.15 non-degradation, in one direction: "On a caching instance, a body
    // that fails to fetch is a failed import that retries and eventually
    // reports — never a work quietly reclassified as a link, because that turns
    // a temporary source failure into a permanent loss of something the reader
    // asked this instance to keep."
    //
    // The library item was written at the line above, before the units, so
    // that a cancelled import leaves a readable stub rather than orphaned
    // content. That is the right order for a *cancel*, and it is exactly the
    // shape the spec forbids for a *failure*: the item now has a title, a
    // summary and a `source_url`, and a reader looking at it sees a work that
    // looks imported and is not. So the failure is recorded on the import row —
    // `state = 'failed'` with a machine-readable code — and the error still
    // propagates so the queue retries. The item is left in place deliberately:
    // deleting it would be the deletion workflow of §10.4, not an import's
    // decision to make.
    //
    // The other direction needs no code here and that is worth stating: an
    // aggregating instance returns `Ok(vec![])` from `store_units` and is
    // marked `completed`, because storing no body is what it was configured to
    // do. Only a *failure* on a *caching* instance is the degradation §11.15
    // names.
    let stored = match store_units(state, &source, job, &row, &item, body_policy).await {
        Ok(stored) => stored,
        Err(error) => {
            let message = error.message();
            // The write is best-effort in the sense that a failure to record
            // must not replace the real error with a different one: the reader
            // needs to know the body fetch failed, and "could not write the
            // failure" would be a second, worse problem. So this logs and the
            // original error is what propagates.
            if let Err(record_error) =
                fail_import(state, import_job_id, "body_fetch_failed", &message).await
            {
                tracing::warn!(
                    %record_error,
                    "a body fetch failed and the import could not be marked failed"
                );
            }
            return Err(error);
        }
    };

    // §32.7.9: rescue media. Every image URL found in the units is
    // deduplicated and queued for archival. A URL already held by any work
    // returns its existing reference; a new URL creates a reference with a
    // placeholder hash and an availability link. The health monitor fills in
    // the hash on its first check.
    let item = match materialise_work(state, &row, &item, &work).await {
        Ok(item) => item,
        Err(error) => {
            let message = error.message();
            if let Err(record_error) =
                fail_import(state, import_job_id, "materialise_failed", &message).await
            {
                tracing::warn!(
                    %record_error,
                    "materialisation failed and the import could not be marked failed"
                );
            }
            return Err(error);
        }
    };
    let media_summary = rescue_import_media(state.db(), &item, &stored).await;

    // §32.7.10: carry the source's own tags into the taxonomy. `SourceWork::tags`
    // was carried un-mapped through the scraper layer for want of a place to put
    // it; `canonical_entities` and `work_tags` are that place, and without this an
    // imported Pawchive post arrives with no fandom, no pairing and no themes at
    // all. Author-supplied labels are taken as written — a source's own tag is
    // evidence, not a guess to be filtered.
    let tagged = apply_source_tags(state.db(), &work, &row, &item).await;

    let report_json = report_with_media(&plan, &stored, false, &media_summary, tagged);

    finish(state, &row, import_job_id, "completed", &report_json).await?;
    let _ = item_id;
    Ok(())
}

/// How many tags an import attached, for the job report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct TaggedCount {
    applied: usize,
    skipped: usize,
}

/// The tag labels worth writing, in order, de-duplicated case-insensitively.
///
/// Pure, so the filtering rules are testable without a database: blank labels
/// and absurdly long ones are dropped, and a label repeated by a source in
/// different case is written once. A source's own tag is kept even when it
/// looks like ordinary language — `AM` and `May` are real Pawchive labels, and
/// second-guessing them here is how a repaired archive ends up losing evidence.
fn tag_labels(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in tags {
        let label = raw.trim();
        if label.is_empty() || label.len() > 100 {
            continue;
        }
        if out.iter().any(|seen| seen.eq_ignore_ascii_case(label)) {
            continue;
        }
        out.push(label.to_owned());
    }
    out
}

/// Turn stored import bodies into a real work, its units and their revisions.
///
/// This is the missing half of the import path. `store_units` writes bytes and
/// `import_units` provenance; until those become `works`/`units`/`revisions`
/// there is no work for a reader to open and nothing for `apply_source_tags` to
/// tag. The write is deliberately after storage, not instead of it: a retry can
/// resume from the stored checksums without fetching the source again.
///
/// Returns the refreshed library item, because the caller must see the new
/// `work_id` rather than the pre-materialisation snapshot it held.
async fn materialise_work(
    state: &AppState,
    row: &imports::ImportJob,
    item: &imports::LibraryItem,
    source_work: &SourceWork,
) -> Result<imports::LibraryItem, HandlerError> {
    if item.work_id.is_some() {
        return Ok(item.clone());
    }

    let pending: Vec<imports::ImportUnit> = imports::list_import_units(state.db(), &row.id)
        .await
        .map_err(transient)?
        .into_iter()
        .filter(|unit| {
            unit.state == "stored" && unit.unit_id.is_none() && unit.content_blob_checksum.is_some()
        })
        .collect();
    if pending.is_empty() {
        return Ok(item.clone());
    }

    let store = BlobStore::new(state.config().storage.root.clone());
    let mut bodies = Vec::with_capacity(pending.len());
    for unit in pending {
        let checksum = unit
            .content_blob_checksum
            .as_deref()
            .expect("filtered for a checksum");
        let bytes = tokio::fs::read(store.path_for(checksum))
            .await
            .map_err(transient)?;
        let html = String::from_utf8_lossy(&bytes);
        let sanitized = sanitize_fragment(&html, None);
        let plain = html_to_text(&sanitized);
        if plain.trim().is_empty() {
            // A stored-but-empty chapter is not a revision. Leaving the import
            // unit unmaterialised keeps the provenance honest and lets a later
            // fetch replace it.
            continue;
        }
        let document = Document::from_plain(&plain);
        let mut input = RevisionInput::from_document(&document, None);
        input.sanitized_html = sanitized;
        input.plain_text = plain;
        input.word_count = i64::from(document.word_count());
        bodies.push((unit, input));
    }
    if bodies.is_empty() {
        return Ok(item.clone());
    }

    let owner = PseudId::from_str(&row.pseud_id)
        .map_err(|error| fatal(format!("import owner is not a pseud: {error}")))?;
    let title = source_work.title.trim();
    let title = if title.is_empty() {
        "Untitled import"
    } else {
        title
    };
    let work = content::create_work(state.db(), owner, title, Some("public"))
        .await
        .map_err(transient)?;

    for (import_unit, input) in bodies {
        let unit_title = if import_unit.title.trim().is_empty() {
            format!("Chapter {}", import_unit.ordinal)
        } else {
            import_unit.title.clone()
        };
        let unit = content::create_unit(state.db(), work.id, &unit_title)
            .await
            .map_err(transient)?;
        content::append_revision(state.db(), unit.id, work.id, owner, &input, None, None)
            .await
            .map_err(transient)?;
        imports::set_import_unit_unit(state.db(), &import_unit.id, &unit.id.to_string())
            .await
            .map_err(transient)?;
    }

    imports::set_library_item_work(state.db(), &item.id, &work.id.to_string())
        .await
        .map_err(transient)?;

    // Publication is a separate policy judgement. If readiness or the
    // contributor check refuses it, the work and its units still exist as a
    // draft and the import is not rolled back: deleting a reader's stored
    // bodies because a publication rule refused is the deletion workflow, not
    // an import decision.
    let account = AccountId::from_str(&row.account_id)
        .map_err(|error| fatal(format!("import owner is not an account: {error}")))?;
    let actor = Actor {
        account_id: account,
        pseud_id: owner,
        age_state: AgeState::DeclaredAdult,
        trusted_reviewer: false,
    };
    if let Err(error) = content::publish_work(state.db(), &work, &actor, work.version, None).await {
        tracing::warn!(
            import_job_id = %row.id,
            work_id = %work.id,
            %error,
            "an imported work was materialised but not published"
        );
    }

    Ok(
        imports::get_library_item(state.db(), &item.id, &row.account_id)
            .await
            .map_err(transient)?
            .unwrap_or_else(|| item.clone()),
    )
}

/// Attach `work.tags` to the imported work as taxonomy nodes.
///
/// Each tag is created on demand (`create_node` is idempotent on the normalised
/// form) and then linked. Failures are per-tag rather than fatal: a work whose
/// tags cannot be written is still a work, and losing the whole import over one
/// rejected label would be worse than importing it untagged.
async fn apply_source_tags(
    db: &darkhold_db::Database,
    work: &SourceWork,
    row: &imports::ImportJob,
    item: &imports::LibraryItem,
) -> TaggedCount {
    // The work row only exists once the units have been stored. An import
    // that produced no work has nothing to tag, and the source's labels are
    // still visible on the library item itself.
    let Some(work_id) = item.work_id.as_deref() else {
        return TaggedCount {
            applied: 0,
            skipped: work.tags.len(),
        };
    };
    let labels = tag_labels(&work.tags);
    let mut count = TaggedCount {
        applied: 0,
        skipped: work.tags.len() - labels.len(),
    };
    for label in &labels {
        let node = match darkhold_db::taxonomy::create_node(db, "tag", label).await {
            Ok(node) => node,
            Err(error) => {
                tracing::warn!(import_job_id = %row.id, tag = %label, %error,
                    "could not create a taxonomy node for an imported tag");
                count.skipped += 1;
                continue;
            }
        };
        match darkhold_db::taxonomy::tag_work(
            db,
            work_id,
            &node.id,
            darkhold_db::taxonomy::TagAssertion {
                prominence: 1,
                // **The importer's tags are imported tags.** A tag that came in
                // with a source's own metadata is the source's claim, not the
                // instance's, and a reader who sees it is entitled to know
                // which it is.
                source: darkhold_db::taxonomy::TagSource::Imported,
                role: darkhold_db::taxonomy::TagRole::Primary,
            },
        )
        .await
        {
            Ok(_) => count.applied += 1,
            Err(error) => {
                tracing::warn!(import_job_id = %row.id, tag = %label, %error,
                    "could not tag an imported work");
                count.skipped += 1;
            }
        }
    }
    count
}

/// What resolving a source's credential ended in.
enum CredentialOutcome {
    /// The source does not need one.
    NotNeeded,
    /// One was found, and it has not expired.
    Ready(Box<Credentials>),
    /// The source needs one and this account has none for it.
    Missing,
    /// One exists and its expiry has passed.
    Expired(String),
    /// One exists but §11.6 does not permit sending it: unbound, bound to a
    /// different host, or stored without a consent record.
    ///
    /// Carries the store's own message rather than an enum, because the refusal
    /// text is a requirement of §11.6's "actionable status" and rebuilding it at
    /// the call site is how two call sites end up saying different things about
    /// the same requirement.
    Refused(String),
}

/// Find and decrypt the credential this import should use.
///
/// A credential is pseud-scoped (spec §11.6), so the search is by the import's
/// own pseud rather than by account: one reader's login for a source must not
/// become usable by another of their identities, and an import started as one
/// pseud must not silently authenticate as another.
async fn resolve_credentials(
    state: &AppState,
    row: &imports::ImportJob,
    adapter: &dyn SourceAdapter,
) -> Result<CredentialOutcome, HandlerError> {
    let capabilities = adapter.capabilities();
    // The operator's answer to a source's adult-content confirmation. Read
    // once here so every branch below builds its credential the same way.
    let adult_allowed = state.config().imports.adult_allowed;
    let stored = imports::list_source_credentials(state.db(), &row.pseud_id, Some(&row.source_key))
        .await
        .map_err(transient)?;

    if stored.is_empty() {
        // An operator may provision a forum login in the service environment
        // instead of the per-pseud vault. That is the only fallback, it is
        // limited to Questionable Questing, and it is read here rather than in
        // the adapter so the secret still never reaches a log line or a job
        // payload. A reader's own stored credential always wins over it.
        if capabilities.authentication != darkhold_scrapers::AuthKind::None {
            let adapter_key = darkhold_scrapers::sources::adapter_key_for(&row.source_key);
            if matches!(adapter_key, "qq" | "questionablequesting") {
                if let (Ok(username), Ok(secret)) = (
                    std::env::var("DARKHOLD_QQ_USERNAME"),
                    std::env::var("DARKHOLD_QQ_PASSWORD"),
                ) {
                    if !username.trim().is_empty() && !secret.is_empty() {
                        return Ok(CredentialOutcome::Ready(Box::new(Credentials {
                            source_key: SourceKey::new(adapter_key.to_owned()),
                            username,
                            secret,
                            adult_allowed,
                        })));
                    }
                }
            }
        }
        // A source that needs no login can still gate a page behind an adult
        // confirmation (AO3's `view_adult=true`, efiction's acknowledgement).
        // There is no credential to carry the operator's answer on, so the
        // answer is the credential: a name-less one whose only fact is
        // `adult_allowed`. Adapters that do not read it ignore the value.
        if capabilities.authentication == darkhold_scrapers::AuthKind::None && adult_allowed {
            return Ok(CredentialOutcome::Ready(Box::new(
                Credentials::new(
                    darkhold_scrapers::sources::adapter_key_for(&row.source_key).to_owned(),
                    "",
                    "",
                )
                .with_adult(true),
            )));
        }
        return Ok(match capabilities.authentication {
            darkhold_scrapers::AuthKind::None => CredentialOutcome::NotNeeded,
            _ => CredentialOutcome::Missing,
        });
    }

    // Most recently used first is the order the repository returns; a reader who
    // saved two logins gets the one they last used, not an arbitrary one.
    let Some(chosen) = stored
        .into_iter()
        .find(|credential| credential.status != "revoked")
    else {
        return Ok(CredentialOutcome::Missing);
    };

    if let Some(expires_at) = &chosen.expires_at {
        if expired(expires_at, OffsetDateTime::now_utc()) {
            imports::set_credential_status(state.db(), &chosen.id, "expired", true)
                .await
                .map_err(transient)?;
            // §11.6's audit trail, and `expired` is an event of its own rather
            // than a use: it is the moment the credential stopped being usable,
            // and a trail that only recorded successes would date the end of a
            // login from its next successful use, which can be never.
            imports::record_credential_event(
                state.db(),
                &chosen.id,
                &chosen.pseud_id,
                imports::CredentialEvent::Expired,
            )
            .await
            .map_err(transient)?;
            return Ok(CredentialOutcome::Expired(expires_at.clone()));
        }
    }

    if chosen.secret_id.is_empty() {
        return Ok(CredentialOutcome::Missing);
    }

    // §11.6 origin binding, enforced on the path that actually decrypts. The
    // expiry check above reads only a date; this is the first point at which the
    // secret would leave the process, so this is where the host it is bound to
    // has to match. Refusing here means the import pauses with the store's own
    // message rather than a fetch that a lookalike domain receives.
    //
    // The host comes from the adapter rather than the URL being fetched: the
    // adapter's declared host is what §11.6 means by "origin", and a fetcher
    // could legitimately be pointed at a path on that host, but never at another
    // host with the credential attached.
    if let Some(host) = adapter.hosts().into_iter().next() {
        if let Err(refusal) = chosen.usable_for(&host, &rfc3339_now()) {
            return Ok(CredentialOutcome::Refused(refusal.message()));
        }
    }

    let cipher = crate::secrets::load_cipher(
        &state.config().storage.root,
        state.config().security.secret_key_file.as_deref(),
        !state.config().environment.is_development(),
    )
    .map_err(|error| fatal(format!("the instance's secret key is unusable: {error}")))?;

    let secret = crate::secrets::open_secret(state.db(), &cipher, &chosen.secret_id)
        .await
        .map_err(transient)?
        .ok_or_else(|| fatal("the saved credential's secret row is gone"))?;

    imports::set_credential_status(state.db(), &chosen.id, "active", true)
        .await
        .map_err(transient)?;

    // `used`, recorded at the moment of use and not at the moment of storage, so
    // "when did we last send this login to the source" has an answer that is not
    // "when did the reader save it".
    imports::record_credential_event(
        state.db(),
        &chosen.id,
        &chosen.pseud_id,
        imports::CredentialEvent::Used,
    )
    .await
    .map_err(transient)?;

    Ok(CredentialOutcome::Ready(Box::new(Credentials {
        source_key: SourceKey::new(
            darkhold_scrapers::sources::adapter_key_for(&row.source_key).to_owned(),
        ),
        username: chosen.label.clone(),
        secret,
        adult_allowed,
    })))
}

/// The current instant in the shape the credential columns hold.
///
/// One function rather than a second call to `now_utc` formatted inline, because
/// `usable_for` compares against an RFC 3339 string and the two formats have to
/// agree: a `usable_for` call that formatted the instant differently would refuse
/// every credential, which is a failure that looks like a feature working.
fn rfc3339_now() -> String {
    crate::routes::imports::format_time(OffsetDateTime::now_utc())
}

/// Whether an RFC 3339 instant is in the past.
///
/// Unparseable counts as expired: a date we cannot read is not a promise that
/// the credential is still good, and treating it as valid would mean sending a
/// credential that the source has already rejected.
fn expired(raw: &str, now: OffsetDateTime) -> bool {
    match OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339) {
        Ok(at) => at <= now,
        Err(_) => true,
    }
}

/// Turn a source failure into the queue's decision.
///
/// The mapping is the whole point of the error categories: `NotFound` is fatal
/// because the work will not come back, `RateLimited` and `Blocked` are
/// transient because the site is asking for patience, and a credential the
/// source rejected is fatal because retrying will send the same rejected
/// credential five more times.
fn classify(error: darkhold_scrapers::SourceError, source_key: &str) -> HandlerError {
    use darkhold_scrapers::SourceError as E;
    match error {
        E::NotFound => fatal(format!(
            "the {source_key} source has no work at that address; check the link"
        )),
        E::Unsupported(message) => fatal(format!("{source_key} cannot do this: {message}")),
        E::AuthRequired(message) => fatal(format!(
            "the {source_key} source refused the credential: {message}"
        )),
        E::Parse(message) => fatal(format!(
            "{source_key} sent a page this build cannot read: {message}"
        )),
        E::Refused(message) => fatal(format!("{source_key}: {message}")),
        // A moderation hold, a withdrawn work, a takedown in progress: the source
        // answered, and its answer is no. Fatal rather than transient because a
        // hold is a state the *source* is in rather than a refusal aimed at us —
        // retrying asks the same question and gets the same answer, five times,
        // while a reader waits for an import that will never arrive.
        E::Withheld(message) => fatal(format!(
            "the {source_key} source holds that work but will not serve it: {message}"
        )),
        // Blocked and rate-limited are the same instruction to us: wait. A
        // retry budget is the queue's job, not this function's.
        // A 429 that named a wait is the one transient failure the source
        // itself says when it is worth trying again: the queue's own backoff
        // would retry inside that window and earn another 429 (measured: SV
        // answered 429 with `retry-after 120` nine times in a row and the
        // attempt budget was spent on a source that had already told us when
        // to come back).
        E::RateLimited {
            message,
            retry_after_secs,
        } => {
            let text = format!("{source_key} is rate limiting us: {message}");
            match retry_after_secs {
                Some(seconds) => HandlerError::TransientAfter {
                    message: text,
                    retry_after_secs: seconds,
                },
                None => HandlerError::Transient(text),
            }
        }
        E::Blocked => HandlerError::Transient(format!(
            "{source_key} refused the request as automated; it may pass on a later attempt"
        )),
        E::Network(message) => HandlerError::Transient(format!("{source_key}: {message}")),
        E::Internal(message) => HandlerError::Transient(format!("{source_key}: {message}")),
    }
}

/// The code to record when the source says the work is gone, or `None`.
///
/// Two variants and no more, because the two mean different things and only one
/// of them is a loss. `NotFound` is a dead link; `Withheld` is a work the source
/// holds and will not serve — a moderation hold, a takedown in progress. Both are
/// states the *source* is in, both are fatal rather than transient, and both mean
/// this instance cannot get the text again without the source changing its mind.
///
/// Everything else is deliberately excluded, and the exclusions are the point:
///
/// * `RateLimited`, `Blocked`, `Network` — transient. The work is not gone, the
///   fetch was unlucky, and the queue is already retrying. Counting these would
///   make a busy afternoon look like a preservation debt.
/// * `AuthRequired` — a credential problem. An operator who logs in again fixes
///   it, and the work is still there.
/// * `Parse`, `Unsupported`, `Internal`, `Refused` — this instance's problem, not
///   the origin's. A parser that cannot read a page says nothing about whether
///   the work exists.
fn origin_gone_code(error: &darkhold_scrapers::SourceError) -> Option<&'static str> {
    use darkhold_scrapers::SourceError as E;
    match error {
        E::NotFound => Some("not_found"),
        E::Withheld(_) => Some("withheld"),
        _ => None,
    }
}

/// Record progress, ignoring a lost lease.
///
/// A progress row is a courtesy to whoever is watching; failing a running import
/// because its progress could not be written would be the tail wagging the dog.
async fn progress(
    state: &AppState,
    job: JobId,
    permille: i64,
    checkpoint: Option<&str>,
) -> Result<(), HandlerError> {
    jobs::progress(state.db(), job, permille.clamp(0, 1000), checkpoint)
        .await
        .map_err(transient)
}

/// Mark an import failed with a machine-readable code and a human message.
async fn fail_import(
    state: &AppState,
    id: &str,
    code: &str,
    message: &str,
) -> Result<(), HandlerError> {
    imports::set_import_state(
        state.db(),
        id,
        "failed",
        None,
        Some(&json!({ "error": code, "message": message }).to_string()),
    )
    .await
    .map_err(transient)
}

/// The policy's view of an arrival (M69-23), built from what the adapter actually reported.
///
/// Every field is something the source published — nothing is guessed. The host comes from the canonical URL the adapter normalised
/// (a missing host is the empty string, which no `host_in` rule matches, so an unparseable URL queues rather than sneaking in on a
/// host rule). Tags are lowercased, sorted and deduplicated here rather than in the rule evaluator, so a `tag_all` rule compares the
/// same shape every time and the candidate JSON stored beside a held arrival is canonical.
fn intake_candidate(work: &SourceWork) -> darkhold_domain::intake::IntakeCandidate {
    let host = url::Url::parse(&work.source_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_lowercase))
        .unwrap_or_default();
    let mut tags: Vec<String> = work.tags.iter().map(|tag| tag.to_lowercase()).collect();
    tags.sort();
    tags.dedup();
    darkhold_domain::intake::IntakeCandidate {
        host,
        language: work.language.clone().unwrap_or_default().to_lowercase(),
        words: work.word_count.unwrap_or(0),
        tags,
        title: work.title.clone(),
        complete: matches!(work.status, darkhold_scrapers::WorkStatus::Complete),
    }
}

/// Merge a second Pawchive post into the provenance of the one library work.
///
/// The fresh value remains authoritative for title, tags and timestamps; only
/// the list of source URLs grows. This is why a chapter import does not erase
/// the URLs of chapters imported earlier.
fn provenance_with_sources(
    existing: Option<&str>,
    fresh: &str,
    work_key: &str,
    source_url: &str,
) -> String {
    let mut value: Value = serde_json::from_str(fresh).unwrap_or_else(|_| json!({}));
    let mut urls: Vec<String> = Vec::new();
    if let Some(old) = existing {
        if let Ok(old_value) = serde_json::from_str::<Value>(old) {
            if let Some(array) = old_value.get("source_urls").and_then(Value::as_array) {
                for entry in array.iter().filter_map(Value::as_str) {
                    urls.push(entry.to_owned());
                }
            }
        }
    }
    if !urls.iter().any(|url| url == source_url) {
        urls.push(source_url.to_owned());
    }
    value["source_urls"] = json!(urls);
    value["pawchive_work_key"] = json!(work_key);
    value.to_string()
}

/// The library row for a previewed work.
fn library_input(
    work: &SourceWork,
    row: &imports::ImportJob,
    body_audience: &str,
) -> imports::LibraryItemInput {
    imports::LibraryItemInput {
        title: work.title.clone(),
        author_text: work.author_text.clone(),
        author_url: work.author_url.clone(),
        summary: work.summary.clone(),
        language: work.language.clone(),
        word_count: work.word_count,
        status: work.status.as_str().to_owned(),
        source_url: work.source_url.clone(),
        // Through the shared formatter, not `Rfc3339` directly: a scraper's date can carry
        // nanoseconds, and the column only accepts second precision (migration 0132).
        source_updated_at: work.updated_at.map(darkhold_db::identity::format_rfc3339),
        provenance_json: json!({
            "source": row.source_key,
            "source_url": row.source_url,
            "import_job_id": row.id,
            "body_audience": body_audience,
            "tags": work.tags.clone(),
        })
        .to_string(),
    }
}

#[doc(hidden)]
pub fn library_input_for_test(
    work: &SourceWork,
    row: &imports::ImportJob,
    body_audience: &str,
) -> imports::LibraryItemInput {
    library_input(work, row, body_audience)
}

/// The planner's view of one stored unit.
fn to_identity(unit: &imports::ImportUnit) -> UnitIdentity {
    UnitIdentity {
        source_unit_key: unit.source_unit_key.clone(),
        ordinal: u32::try_from(unit.ordinal).unwrap_or(u32::MAX),
        title: unit.title.clone(),
        word_count: None,
    }
}

/// The planner's view of one unit a source just reported.
fn to_identity_ref(unit: &darkhold_scrapers::UnitRef) -> UnitIdentity {
    UnitIdentity {
        source_unit_key: unit.source_unit_key.clone(),
        ordinal: unit.ordinal,
        title: unit.title.clone(),
        word_count: None, // Preview doesn't count words; grading will be Held until import
    }
}

/// What one unit's storage ended in.
#[derive(Debug, Clone)]
struct StoredUnit {
    ordinal: u32,
    source_unit_key: String,
    title: String,
    checksum: Option<String>,
    note: Option<String>,
    stored: bool,
    /// Image URLs found in this unit's source body, for media rescue (§32.7.9).
    image_urls: Vec<String>,
}

/// Everything a unit-store needs from the source side.
///
/// Grouped into one struct because the alternative is a seven-argument function
/// whose arguments are all references to things that must agree with each other
/// — the fetcher's allow-list came from the adapter, and the work came from that
/// adapter's preview. Passing them separately invites a caller to mix two
/// sources' halves.
struct SourceFetch<'a> {
    registry: &'a Registry,
    fetcher: &'a dyn Fetcher,
    credentials: Option<&'a Credentials>,
    work: &'a SourceWork,
}

/// Fetch and store a work's units, resuming rather than starting over.
///
/// The rule this function exists to hold: **a retry does not re-read what is
/// already stored.** On the first attempt every unit is fetched in one bulk
/// request, because one request per work is what a source would rather receive.
/// On a retry, only the units that failed are fetched again, and only where
/// the adapter can address a single unit — which it advertises, so a source
/// that cannot is not asked to pretend (§11.7).
async fn store_units(
    state: &AppState,
    source: &SourceFetch<'_>,
    job: JobId,
    row: &imports::ImportJob,
    item: &imports::LibraryItem,
    body_policy: BodyPolicy,
) -> Result<Vec<StoredUnit>, HandlerError> {
    let registry = source.registry;
    let fetcher = source.fetcher;
    let work = source.work;
    let credentials = source.credentials;
    let adapter_key = darkhold_scrapers::sources::adapter_key_for(&row.source_key).to_owned();
    let adapter = registry
        .by_key(&SourceKey::new(adapter_key.clone()))
        .map_err(|error| {
            fatal(format!(
                "no adapter for source {:?} (resolved to {adapter_key:?}): {error}",
                row.source_key
            ))
        })?;

    // §11.15: an aggregating instance never fetches a body into its storage. The
    // check is HERE, at the one place a body is about to be stored, rather than
    // at the fetch site — because the property is about *storage*, and a
    // `Metadata` fetch that happened to return prose is still prose this
    // instance must not keep. Checking earlier would put the rule in two places
    // (the fetch and the write) and the write is the one that cannot be bypassed.
    //
    // The refusal is `Ok(vec![])` and not an `Err`, and that is deliberate: an
    // aggregating instance importing a work is a *success*. It has the metadata,
    // the attribution and the canonical link, which is the whole of what §11.15
    // says such an instance produces. Returning an error would mark the import
    // failed, and the reader would see a failed import for a work that was in
    // fact imported exactly as this instance intends.
    // TA1: a metadata-only discovery job decides not to store a body before
    // retention is consulted. This keeps the broad aggregation pass from ever
    // growing into a body crawl, whatever the instance retention policy says.
    if body_policy == BodyPolicy::Skip {
        tracing::info!(
            source = %row.source_key,
            "metadata-only import: body storage skipped by job policy"
        );
        return Ok(Vec::new());
    }

    let retention = darkhold_db::retention::resolve_for_source(
        state.db(),
        Some(&row.source_key),
        /* source_blocked */ false,
        /* vanished */ false,
    )
    .await
    .map_err(transient)?;
    if let Err(refusal) =
        darkhold_domain::retention::check_body_allowed(&retention, Some(&row.source_key))
    {
        if body_policy == BodyPolicy::Store {
            return Err(fatal(format!(
                "this import requires a body but storage is refused by {}: {}",
                refusal.code(),
                refusal.message()
            )));
        }
        tracing::info!(
            source = %row.source_key,
            code = refusal.code(),
            "an aggregating instance is not storing this work's body"
        );
        return Ok(Vec::new());
    }

    let previous = imports::list_import_units(state.db(), &row.id)
        .await
        .map_err(transient)?;
    let already_stored: std::collections::HashSet<String> = previous
        .iter()
        .filter(|unit| unit.state == "stored")
        .map(|unit| unit.source_unit_key.clone())
        .collect();
    let failed: Vec<u32> = previous
        .iter()
        .filter(|unit| unit.state == "failed")
        .filter_map(|unit| u32::try_from(unit.ordinal).ok())
        .collect();

    let capabilities = adapter.capabilities();
    // Bulk for a fresh import; per-unit for a retry, and only when the source
    // genuinely addresses units one at a time. Anything else is a bulk fetch
    // whose already-stored units are skipped rather than re-read.
    let per_unit_retry = !previous.is_empty() && !failed.is_empty() && capabilities.per_unit_fetch;

    let fetched = if per_unit_retry {
        let mut units = Vec::new();
        for ordinal in &failed {
            if jobs::is_cancelled(state.db(), job)
                .await
                .map_err(transient)?
            {
                return Err(HandlerError::Cancelled);
            }
            match adapter
                .fetch_unit(fetcher, work, *ordinal, credentials)
                .await
            {
                Ok(unit) => units.push(unit),
                Err(error) => {
                    let note = classify(error, &row.source_key).message();
                    imports::upsert_import_unit(
                        state.db(),
                        &row.id,
                        Some(&item.id),
                        &imports::ImportUnitInput {
                            source_unit_key: format!("ordinal-{ordinal}"),
                            ordinal: i64::from(*ordinal),
                            title: String::new(),
                            state: "failed".to_owned(),
                            content_blob_checksum: None,
                            note: Some(note),
                        },
                    )
                    .await
                    .map_err(transient)?;
                    tracing::warn!(ordinal, source = %row.source_key, "a unit could not be re-read");
                }
            }
        }
        units
    } else {
        adapter
            .fetch_units(fetcher, work, credentials)
            .await
            .map_err(|error| classify(error, &row.source_key))?
    };

    let store = BlobStore::new(state.config().storage.root.clone());
    let total = i64::try_from(fetched.len()).unwrap_or(i64::MAX).max(1);
    let mut outcomes = Vec::with_capacity(fetched.len());
    let mut any_failed = false;

    for (index, unit) in fetched.iter().enumerate() {
        // Between units of work: a ten-minute import that ignores a cancel is a
        // lie about what cancelling does.
        if jobs::is_cancelled(state.db(), job)
            .await
            .map_err(transient)?
        {
            return Err(HandlerError::Cancelled);
        }

        if already_stored.contains(&unit.source_unit_key) {
            outcomes.push(StoredUnit {
                ordinal: unit.ordinal,
                source_unit_key: unit.source_unit_key.clone(),
                title: unit.title.clone(),
                checksum: None,
                note: Some("already held from an earlier attempt".to_owned()),
                stored: true,
                image_urls: Vec::new(),
            });
            continue;
        }

        let bytes = unit.content_html.as_bytes();
        match store.put(state.db(), bytes, "text/html").await {
            Ok((checksum, _key)) => {
                store
                    .reference(state.db(), &checksum, UNIT_OWNER_TYPE, &item.id)
                    .await
                    .map_err(transient)?;
                imports::upsert_import_unit(
                    state.db(),
                    &row.id,
                    Some(&item.id),
                    &imports::ImportUnitInput {
                        source_unit_key: unit.source_unit_key.clone(),
                        ordinal: i64::from(unit.ordinal),
                        title: unit.title.clone(),
                        state: "stored".to_owned(),
                        content_blob_checksum: Some(checksum.clone()),
                        note: None,
                    },
                )
                .await
                .map_err(transient)?;
                outcomes.push(StoredUnit {
                    ordinal: unit.ordinal,
                    source_unit_key: unit.source_unit_key.clone(),
                    title: unit.title.clone(),
                    checksum: Some(checksum),
                    note: None,
                    stored: true,
                    image_urls: unit.image_urls.clone(),
                });
            }
            Err(error) => {
                // One unit that cannot be written does not throw away the
                // units that already were. It is recorded and the import
                // carries on, then fails at the end so the queue retries it.
                let note = error.to_string();
                imports::upsert_import_unit(
                    state.db(),
                    &row.id,
                    Some(&item.id),
                    &imports::ImportUnitInput {
                        source_unit_key: unit.source_unit_key.clone(),
                        ordinal: i64::from(unit.ordinal),
                        title: unit.title.clone(),
                        state: "failed".to_owned(),
                        content_blob_checksum: None,
                        note: Some(note.clone()),
                    },
                )
                .await
                .map_err(transient)?;
                outcomes.push(StoredUnit {
                    ordinal: unit.ordinal,
                    source_unit_key: unit.source_unit_key.clone(),
                    title: unit.title.clone(),
                    checksum: None,
                    note: Some(note),
                    stored: false,
                    image_urls: unit.image_urls.clone(),
                });
                any_failed = true;
            }
        }

        let done = i64::try_from(index + 1).unwrap_or(i64::MAX);
        let permille = PREVIEW_PERMILLE + (950 * done / total);
        progress(state, job, permille, Some(unit.source_unit_key.as_str())).await?;
    }

    if any_failed {
        let failed = outcomes.iter().filter(|outcome| !outcome.stored).count();
        return Err(HandlerError::Transient(format!(
            "{failed} of {} unit(s) could not be stored; the rest are held, and a retry will only re-read what failed",
            outcomes.len()
        )));
    }

    Ok(outcomes)
}

/// The `source_key` a bundle job carries. Defined here rather than in the route because the worker is what has to
/// recognise it; the route imports this constant so the two cannot drift.
pub const BUNDLE_SOURCE_KEY: &str = "bundle";

/// Import one verified bundle.
///
/// The route has already refused anything that is not a well-formed archive and stored it as a blob; this function's job
/// is to write the library item and the body through the *same* writers a fetched unit goes through. It reads the archive
/// back from storage instead of taking it through the queue payload for two reasons: a queue payload carrying 9 MB is a
/// payload every worker listing has to move, and a retry then re-reads exactly the bytes the upload verified.
///
/// **What a bundle does not carry, measured from a real export** (`tools/export_bundle.py`, 2026-11-06): no author, no
/// summary, no language, no word count and no status. Only `title`, `tags`, `audience`, `canonical_url`, `created_at` and
/// the body. So the item is written with an empty author and summary and `status = "unknown"` — inventing them from the
/// body would be the importer guessing, which §11.2 refuses — and the reader fills them in. This is the honest shape of a
/// restore: the words are exact, the metadata is a stub.
async fn process_bundle(
    state: &AppState,
    row: &imports::ImportJob,
    import_job_id: &str,
) -> Result<(), HandlerError> {
    let units = imports::list_import_units(state.db(), &row.id)
        .await
        .map_err(transient)?;
    // A missing unit is a race the route CAN produce, and it did on the first live run: `import_jobs.job_id` is a
    // foreign key to the queue, so the route has to enqueue before it can write the import row — which means a worker may
    // claim the job while the archive is still being attached (`error=a bundle import has no unit; the archive was never
    // attached` was the terminal failure). The fix is not to reorder what the schema forbids reordering, and not to hide
    // the condition: it is to say what is happening and let the queue's own retry policy bound it. The route's writes take
    // ~130 ms, so one retry succeeds; a row that never gets its unit exhausts the retry budget and fails with this text.
    let unit = units.first().ok_or_else(|| {
        HandlerError::Transient(
            "the archive is still being attached to this import; the request writes it after it queues the job".to_owned(),
        )
    })?;
    let checksum = unit
        .content_blob_checksum
        .clone()
        .ok_or_else(|| fatal("the bundle unit carries no archive checksum"))?;

    let store = BlobStore::new(state.config().storage.root.clone());
    let archive = store
        .get(state.db(), &checksum)
        .await
        .map_err(transient)?
        .ok_or_else(|| {
            fatal(format!(
                "the archive {checksum} is referenced by this import and absent from storage"
            ))
        })?;
    let item = darkhold_domain::bundle::BundleItem::open(&archive)
        .map_err(|error| fatal(error.to_string()))?;

    // M69-04, the same guard as the URL path: a bundle restore is another way the same work arrives, and a takedown that
    // only stopped the scraper would be half a takedown. A bundle carries no author, so the key is (title, "", unknown) —
    // which is why the tombstone is keyed on what the importer actually has rather than on what a filing form wished for.
    let tombstone_now = darkhold_db::identity::now_rfc3339();
    if let Some(refusal) =
        tombstones_enabled(state, &item.manifest.title, "", &tombstone_now).await?
    {
        let message = format!(
            "\"{}\" is taken down (tombstone {}, filed {} for: {}); the restore was refused",
            item.manifest.title, refusal.tombstone, refusal.filed_at, refusal.reason
        );
        fail_import(state, import_job_id, "tombstoned", &message).await?;
        return Ok(());
    }

    // The item exists before the body so the blob has an owner, exactly as the URL path does it — and a cancelled import
    // then leaves a readable stub rather than orphaned content.
    let library_input = imports::LibraryItemInput {
        title: item.manifest.title.clone(),
        author_text: String::new(),
        author_url: None,
        summary: String::new(),
        language: None,
        word_count: None,
        status: "unknown".to_owned(),
        source_url: row.source_url.clone(),
        source_updated_at: item.manifest.created_at.clone(),
        provenance_json: serde_json::json!({
            "source": row.source_key,
            "source_url": row.source_url,
            "import_job_id": row.id,
            // The one line that makes a restored work distinguishable from an imported one, and the reason a reader can
            // tell what they are looking at.
            "restored_from": {
                "site": item.manifest.site,
                "bundle_id": item.manifest.id,
                "exported_at": item.manifest.exported_at,
                "generator": item.manifest.generator,
            },
        })
        .to_string(),
    };
    let library_item = imports::upsert_library_item(
        state.db(),
        &row.account_id,
        &row.source_key,
        &item.manifest.id,
        &library_input,
    )
    .await
    .map_err(transient)?;

    if row.dry_run {
        imports::upsert_import_unit(
            state.db(),
            &row.id,
            Some(&library_item.id),
            &imports::ImportUnitInput {
                source_unit_key: item.manifest.id.clone(),
                ordinal: 1,
                title: item.manifest.title.clone(),
                state: "pending".to_owned(),
                content_blob_checksum: Some(checksum.clone()),
                note: Some("dry run: the body was verified and not stored".to_owned()),
            },
        )
        .await
        .map_err(transient)?;
        let report = serde_json::json!({
            "dry_run": true,
            "title": item.manifest.title,
            "body_bytes": item.body.len(),
            "attachments": item.files.keys().collect::<Vec<_>>(),
        })
        .to_string();
        return finish(state, row, import_job_id, "completed", &report).await;
    }

    // The body, through the same store → reference → record sequence a fetched unit uses. `text/markdown` because that is
    // what the exporter writes; the product renders it, so converting it here would be a second renderer.
    let body_bytes = item.body.as_bytes();
    let (body_checksum, _key) = match store.put(state.db(), body_bytes, "text/markdown").await {
        Ok(put) => put,
        Err(error) => {
            // The item exists and the body does not. That is a failed import with a code a reader can act on, not a log
            // line — and the error still propagates so the queue retries.
            fail_import(
                state,
                import_job_id,
                "bundle_store_failed",
                &error.to_string(),
            )
            .await?;
            return Err(transient(error));
        }
    };
    store
        .reference(
            state.db(),
            &body_checksum,
            UNIT_OWNER_TYPE,
            &library_item.id,
        )
        .await
        .map_err(transient)?;
    imports::upsert_import_unit(
        state.db(),
        &row.id,
        Some(&library_item.id),
        &imports::ImportUnitInput {
            source_unit_key: item.manifest.id.clone(),
            ordinal: 1,
            title: item.manifest.title.clone(),
            state: "stored".to_owned(),
            content_blob_checksum: Some(body_checksum.clone()),
            note: None,
        },
    )
    .await
    .map_err(transient)?;

    let report = serde_json::json!({
        "restored": true,
        "title": item.manifest.title,
        "bundle_id": item.manifest.id,
        "site": item.manifest.site,
        "body_bytes": item.body.len(),
        "body_checksum": body_checksum,
        "attachments": item.files.keys().collect::<Vec<_>>(),
    })
    .to_string();
    finish(state, row, import_job_id, "completed", &report).await
}

/// Write the import's final state and report.
async fn finish(
    state: &AppState,
    row: &imports::ImportJob,
    import_job_id: &str,
    state_name: &str,
    report: &str,
) -> Result<(), HandlerError> {
    imports::set_import_state(state.db(), import_job_id, state_name, None, Some(report))
        .await
        .map_err(transient)?;
    if let Some(item_id) = &row.library_item_id {
        imports::touch_library_item_synced(state.db(), item_id)
            .await
            .map_err(transient)?;
    }
    Ok(())
}

/// Build the import report JSON, including media rescue stats (§32.7.9) and
/// the taxonomy tags applied (§32.7.10).
fn report_with_media(
    plan: &ImportPlan,
    stored: &[StoredUnit],
    dry_run: bool,
    media: &darkhold_db::media_resilience::ImportMediaSummary,
    tagged: TaggedCount,
) -> String {
    let base = report(plan, stored, dry_run);
    // Merge the media summary into the existing JSON object.
    let mut obj: serde_json::Value = serde_json::from_str(&base).unwrap_or_default();
    if let Some(inner) = obj.as_object_mut() {
        inner.insert(
            "media_rescue".to_owned(),
            serde_json::json!({
                "total_urls": media.total_urls,
                "already_held": media.already_held,
                "new_references": media.new_references,
                "unparseable": media.unparseable,
            }),
        );
        // A count of tags written, and of labels declined. Reported so an
        // import that silently produced an untagged work is visible in the job
        // row rather than discovered later on the work page.
        inner.insert(
            "tags".to_owned(),
            serde_json::json!({
                "applied": tagged.applied,
                "skipped": tagged.skipped,
            }),
        );
    }
    obj.to_string()
}

/// §32.7.9: rescue every image URL from an import's units.
///
/// For each unit's `image_urls`, deduplicate within the import and call
/// `upsert_media_reference_for_import`, which checks for an existing
/// availability link by URL and creates a new reference if none exists. The
/// summary counts URLs, deduplicated URLs, and new references created.
async fn rescue_import_media(
    db: &darkhold_db::Database,
    item: &imports::LibraryItem,
    stored: &[StoredUnit],
) -> darkhold_db::media_resilience::ImportMediaSummary {
    use darkhold_db::media_resilience;

    let mut total_urls = 0;
    let mut already_held = 0;
    let mut new_references = 0;
    let mut unparseable = 0;
    let mut seen = std::collections::HashSet::new();

    for unit in stored {
        for url in &unit.image_urls {
            total_urls += 1;
            // Deduplicate within the import: a URL that appears in two units
            // of the same work creates one media reference, not two.
            if !seen.insert(url.clone()) {
                continue;
            }
            match media_resilience::upsert_media_reference_for_import(
                db,
                &item.id,
                Some(&unit.source_unit_key),
                url,
            )
            .await
            {
                Ok((created, _id)) => {
                    if created {
                        new_references += 1;
                    } else {
                        already_held += 1;
                    }
                }
                Err(_) => {
                    unparseable += 1;
                }
            }
        }
    }

    media_resilience::ImportMediaSummary {
        total_urls,
        already_held,
        new_references,
        unparseable,
    }
}

/// The report, as JSON: what the plan said, and what each unit ended up as.
///
/// It is stored rather than recomputed so that "what did this import do?" has an
/// answer after the fact, including for the imports that did not finish.
fn report(plan: &ImportPlan, stored: &[StoredUnit], dry_run: bool) -> String {
    let (kind, changes) = match plan {
        ImportPlan::Create => ("create", Vec::new()),
        ImportPlan::NoChange => ("no_change", Vec::new()),
        ImportPlan::Update { changes } => (
            "update",
            changes
                .iter()
                .map(|change| match change {
                    UnitChange::Added { unit } => json!({
                        "kind": "added",
                        "source_unit_key": unit.source_unit_key,
                        "ordinal": unit.ordinal,
                        "title": unit.title,
                    }),
                    UnitChange::Removed { unit } => json!({
                        "kind": "removed",
                        "source_unit_key": unit.source_unit_key,
                        "ordinal": unit.ordinal,
                        "title": unit.title,
                    }),
                    UnitChange::Reordered {
                        source_unit_key,
                        from,
                        to,
                    } => json!({
                        "kind": "reordered",
                        "source_unit_key": source_unit_key,
                        "from": from,
                        "to": to,
                    }),
                    UnitChange::Retitled {
                        source_unit_key,
                        was,
                        now,
                    } => json!({
                        "kind": "retitled",
                        "source_unit_key": source_unit_key,
                        "was": was,
                        "now": now,
                    }),
                })
                .collect(),
        ),
    };

    json!({
        "dry_run": dry_run,
        "plan": kind,
        "changes": changes,
        "added": plan.added(),
        "removed": plan.removed(),
        "reordered": plan.reordered(),
        "retitled": plan.retitled(),
        "stored": stored.iter().filter(|unit| unit.stored).count(),
        "failed": stored.iter().filter(|unit| !unit.stored).count(),
        "units": stored
            .iter()
            .map(|unit| {
                json!({
                    "ordinal": unit.ordinal,
                    "source_unit_key": unit.source_unit_key,
                    "title": unit.title,
                    "stored": unit.stored,
                    "checksum": unit.checksum,
                    "note": unit.note,
                })
            })
            .collect::<Vec<Value>>(),
    })
    .to_string()
}

#[cfg(test)]
mod tag_tests {
    use super::tag_labels;

    fn owned(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn keeps_pawchive_labels_that_look_like_ordinary_words() {
        // §32.7.10: a source's own label is evidence. `AM`, `May` and `Anal` are
        // real Pawchive tags, and a filter that dropped short or ambiguous
        // labels is how the repaired archive ended up with no tags at all.
        let labels = tag_labels(&owned(&["AM", "May", "Anal", "OM"]));
        assert_eq!(labels, owned(&["AM", "May", "Anal", "OM"]));
    }

    #[test]
    fn trims_and_drops_blank_labels() {
        let labels = tag_labels(&owned(&["  F/F  ", "", "   ", "\t\n", "Harry Potter"]));
        assert_eq!(labels, owned(&["F/F", "Harry Potter"]));
    }

    #[test]
    fn de_duplicates_case_insensitively_keeping_first_spelling() {
        let labels = tag_labels(&owned(&["F/F", "f/f", "F/F", "Fandom"]));
        assert_eq!(labels, owned(&["F/F", "Fandom"]));
    }

    #[test]
    fn drops_labels_too_long_to_be_reasonable() {
        let long = "x".repeat(101);
        let ok = "y".repeat(100);
        let labels = tag_labels(&[long.clone(), ok.clone()]);
        assert_eq!(labels, owned(&[ok.as_str()]));
    }

    #[test]
    fn an_empty_tag_list_yields_nothing() {
        assert!(tag_labels(&[]).is_empty());
    }
}
