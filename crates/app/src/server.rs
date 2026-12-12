//! HTTP server composition and the middleware stack.
//!
//! Spec §5 requires structured logging with request IDs and a health endpoint;
//! spec §3.5 requires cookie-authenticated state changes to be CSRF-protected;
//! and the rebuild notes in this project's own history make the point that
//! protection belongs in *middleware*, not in whichever handler remembers to
//! call a helper.
//!
//! So every request passes through one stack, defined here and nowhere else:
//!
//! ```text
//! request-context   request id, tracing span, access log, echo header
//! security-headers  CSP, nosniff, frame denial, referrer policy, HSTS
//! cors              explicit origins only, never a wildcard in production
//! timeout           per-request ceiling, so one slow handler cannot pin a slot
//! body-limit        bounded bodies before a handler can be reached
//! router            the application
//! ```

use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use axum::extract::DefaultBodyLimit;
use axum::extract::{Request, State};
use axum::http::{header, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::IntoResponse;
use axum::response::Response;
use axum::Router;
use darkhold_db::migrate::{self, MigrationReport};
use darkhold_db::outbox;
use darkhold_db::Database;
use darkhold_domain::ids::RequestId;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::timeout::TimeoutLayer;
use tracing::Instrument;

use crate::cli::ServeArgs;
use crate::config::{ensure_dir, Config, Environment};
use crate::http::with_request_id;
use crate::limiter::{self, Classified, RouteClass, TrustProxy};
use crate::routes;
use crate::state::AppState;
use crate::{assets, auth, safety, version};

/// How the server treats migrations it finds pending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationPolicy {
    /// Apply pending migrations before serving (development, test).
    Apply,
    /// Refuse to serve with pending migrations (production).
    VerifyOnly,
    /// Ignore schema state entirely (`--no-migrate`).
    Ignore,
}

impl MigrationPolicy {
    /// Decide from the environment and flags.
    #[must_use]
    pub fn for_config(config: &Config, args: &ServeArgs) -> Self {
        if config.environment == Environment::Production {
            // Spec §22: migrations are an explicit deploy step and the server
            // must not surprise an operator by altering the schema at boot.
            Self::VerifyOnly
        } else if args.no_migrate {
            Self::Ignore
        } else {
            Self::Apply
        }
    }
}

/// Server identity recorded for `/health/ready` and the access log.
pub const SERVER_NAME: &str = concat!("darkhold/", env!("CARGO_PKG_VERSION"));

/// Bind, serve, and shut down cleanly.
/// Evaluate every privilege's requirement and store it.
///
/// **A failure here is a warning, not a refusal to start.** The gates fall
/// back to the configured levels when there is no stored requirement, so an
/// instance whose evaluation failed is *stricter* than it should be and never
/// looser — and refusing to start would turn a bookkeeping failure into an
/// outage.
async fn evaluate_privilege_requirements(config: &Config, db: &Database) -> Result<()> {
    let decided = darkhold_db::governance::evaluate_requirements(
        db,
        config.trust.ladder(),
        &config.trust.require,
        &config.trust.elastic_policy(),
    )
    .await?;
    let elastic: Vec<&str> = decided
        .iter()
        .filter(|(_, requirement)| {
            requirement.basis == darkhold_domain::trust::RequirementBasis::Elastic
        })
        .map(|(privilege, _)| privilege.as_str())
        .collect();
    if !elastic.is_empty() {
        tracing::info!(
            privileges = ?elastic,
            "the elastic allocation lowered a privilege's requirement because \
             nobody held it (spec §14.4)"
        );
    }
    Ok(())
}

pub async fn serve(config: Config, db: Database, args: &ServeArgs) -> Result<()> {
    safety::validate_for_startup(&config)?;
    ensure_dir(&config.storage.root)?;

    // Fixed for the process lifetime, so it is published once rather than
    // looked up on every request.
    set_trust_proxy(config.security.trust_proxy);

    apply_migration_policy(&config, &db, MigrationPolicy::for_config(&config, args)).await?;

    // **Evaluate the privilege requirements before serving.** Spec §14.4's
    // elastic allocation depends on the requirement being *stored*, so that it
    // is re-evaluated when a trust level changes rather than on every request.
    // The ladder is configuration, so a restart with a different ladder
    // re-evaluates it — and the evaluation is a pure function of the pool, so
    // it cannot ratchet (spec §14.4's "no ratchet").
    if let Err(error) = evaluate_privilege_requirements(&config, &db).await {
        tracing::error!(
            %error,
            "the privilege requirements could not be evaluated; the gates will use \
             the configured levels until they can be"
        );
    }

    let state = AppState::new(config.clone(), db);
    // The actor document serves `load_public_key_pem`, and every outbound request is signed with
    // `signing_key()`. Both read files under the config dir and both create them on first use; preparing the
    // keypair here means the document a peer fetches at any point after startup is a key this process holds.
    // Best-effort: a read-only config dir logs and the bundled fallback document is still served.
    if let Err(error) = crate::keys::generate_keypair() {
        tracing::warn!(%error, "the federation keypair could not be prepared at startup");
    }
    let backend = state.db().backend().as_str();

    // The catalogue a reader chooses from is the adapters this build carries (M70-13). `upsert_source` claimed in its
    // doc comment that startup called it for every registered adapter; nothing did, so the `sources` table was whatever
    // a migration had seeded and a deploy that added an adapter showed a source nobody could pick.
    crate::source_sync::sync_source_catalogue(&state).await;
    // The directory's built-in categories (§39.2): idempotent, and never a reason to refuse a start.
    match crate::directory_seed::seed_directory_categories(&state).await {
        Ok(active) => tracing::info!(active, "seeded the directory's built-in categories"),
        Err(error) => tracing::warn!(%error, "could not seed the directory categories"),
    }

    // One process is the easier deployment for a self-hosted instance; a second
    // `darkhold worker` process is the better one when the queue is busy. Both
    // are supported and both stop on the same signal.
    if args.with_worker {
        /// The `work_id` an outbox event carries.
        ///
        /// Parsed as JSON, not by splitting on a byte sequence. The previous form was
        /// `payload.split("\"work_id\":\"").nth(1)`, which is correct only for serde_json's *compact* output: a producer that
        /// pretty-printed, reordered keys, or emitted `{"work_id": "…"}` with a space would make every deindex fail with
        /// "missing work_id in payload" — measured, not hypothesised: a spaced payload inserted into a scratch instance was
        /// retried twice and the withdrawal never ran.
        fn payload_work_id(payload: &str) -> String {
            serde_json::from_str::<serde_json::Value>(payload)
                .ok()
                .and_then(|v| v.get("work_id").and_then(|w| w.as_str()).map(str::to_owned))
                .unwrap_or_default()
        }

        // Rebound as `mut` because the ATProto handler is registered *conditionally*: see below.
        let mut worker = crate::worker::Worker::new(crate::worker::WorkerOptions::default())
            .with_topic("publish.index", {
                let handler: crate::worker::TopicHandler = Arc::new(|_state: &AppState, event: &outbox::OutboxEvent| {
                    let work_id = payload_work_id(&event.payload);
                    let state = _state.clone();
                    Box::pin(async move {
                        if work_id.is_empty() {
                            return Err(anyhow::anyhow!("missing work_id in payload"));
                        }
                        let job_payload = serde_json::json!({ "work_id": work_id }).to_string();
                        darkhold_db::jobs::enqueue(
                            state.db(),
                            darkhold_domain::jobs::JobKind::Reindex,
                            &job_payload,
                            Some(&format!("reindex:{}", work_id)),
                            None,
                            5,
                            &darkhold_domain::jobs::RetryPolicy::default(),
                        ).await?;
                        Ok(())
                    })
                });
                handler
            })
            .with_topic("withdraw.deindex", {
                let handler: crate::worker::TopicHandler = Arc::new(|_state: &AppState, event: &outbox::OutboxEvent| {
                    let work_id = payload_work_id(&event.payload);
                    let state = _state.clone();
                    Box::pin(async move {
                        if work_id.is_empty() {
                            return Err(anyhow::anyhow!("missing work_id in payload"));
                        }
                        let sql = state.db().sql(
                            "DELETE FROM works_index_terms WHERE work_id = ?; DELETE FROM works_index WHERE work_id = ?",
                            "DELETE FROM works_index_terms WHERE work_id = $1::uuid; DELETE FROM works_index WHERE work_id = $1::uuid",
                        );
                        match state.db().backend() {
                            darkhold_db::Backend::Sqlite => {
                                sqlx::query(&sql).bind(&work_id).bind(&work_id).execute(state.db().sqlite_pool().expect("sqlite")).await?;
                            }
                            darkhold_db::Backend::Postgres => {
                                sqlx::query(&sql).bind(&work_id).bind(&work_id).execute(state.db().postgres_pool().expect("postgres")).await?;
                            }
                        }
                        // W6 §5: a withdrawn work must not leave a dangling `at://`. Only one handler per topic exists
                        // in this registry, so the bridge's purge rides the withdrawal that already exists rather than
                        // adding a second topic that would have to be produced somewhere. A failure here fails the
                        // event, and the retry is what makes the purge eventually consistent.
                        if state.config().atproto.is_some() {
                            crate::atproto::withdraw_work(&state, &work_id).await?;
                        }
                        Ok(())
                    })
                });
                handler
            })

            // W5 task 4b: the topic `webhook_delivery` documents ("`comment.posted` stays as-is") had no
            // handler registered, so even a produced event would have sat in the outbox. Registered beside
            // `publish.notify`, through the same delivery path: one sender, one signature, one retry policy.
            .with_topic("comment.posted", {
                let handler: crate::worker::TopicHandler = Arc::new(|_state: &AppState, event: &outbox::OutboxEvent| {
                    let state = _state.clone();
                    let event = event.clone();
                    Box::pin(async move {
                        crate::webhook_delivery::deliver_notification(&state, &event).await
                    })
                });
                handler
            })

            .with_topic("publish.notify", {
                let handler: crate::worker::TopicHandler = Arc::new(|_state: &AppState, event: &outbox::OutboxEvent| {
                    let state = _state.clone();
                    let event = event.clone();
                    Box::pin(async move {
                        crate::webhook_delivery::deliver_notification(&state, &event).await
                    })
                });
                handler
            });

        // W6 §2: ATProto is outbound only, so this handler has no moderation surface and no inbound path.
        //
        // It is registered **only when the bridge is configured**, and that is the whole design rather than a
        // convenience. The worker claims only the topics it has handlers for (`deliver_outbox` builds its topic list
        // from the registry, and a topic with no handler is *left alone*), so with no `[atproto]` table the 40,641
        // undelivered `work.published` rows are not touched at all — no attempts, no `last_error`, no warning per row
        // per pass. Registering the handler with the bridge off would either mark those events delivered (losing the
        // backfill the day it is switched on) or churn forty thousand rows through the backoff and a warn line each.
        // Conditional registration defers them by *not asking for them*, which is the mechanism the outbox already has.
        if state.config().atproto.as_ref().is_some_and(|c| c.enabled) {
            worker = worker.with_topic("work.published", {
                let handler: crate::worker::TopicHandler =
                    Arc::new(|_state: &AppState, event: &outbox::OutboxEvent| {
                        let state = _state.clone();
                        let payload = event.payload.clone();
                        Box::pin(
                            async move { crate::atproto::publish_work(&state, &payload).await },
                        )
                    });
                handler
            });
        }
        let worker_state = state.clone();
        tracing::info!(worker = %worker.options().id, "worker running in this process");
        tokio::spawn(async move {
            if let Err(error) = worker.run(&worker_state, shutdown_signal()).await {
                tracing::error!(%error, "the worker stopped with an error");
            }
        });
    }

    // Outbound ActivityPub. The queue, its enqueue and its "sent" transition shipped in M43 with nothing
    // reading them; a peer could follow this instance, be recorded, and never hear an Accept. Ten seconds
    // because that is a human noticing a follow went through, and a pass over an empty queue is one SELECT.
    {
        let delivery_state = state.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(10));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                ticker.tick().await;
                match crate::ap_delivery::drain(&delivery_state, 20).await {
                    Ok((0, 0)) => {}
                    Ok((sent, failed)) => {
                        tracing::info!(sent, failed, "ActivityPub delivery pass");
                    }
                    Err(error) => tracing::warn!(%error, "ActivityPub delivery pass failed"),
                }
            }
        });
    }

    let router = build_router(state);

    let address = format!("{}:{}", config.server.bind, config.server.port);
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .with_context(|| format!("binding {address}"))?;
    let bound = listener.local_addr().context("reading the bound address")?;

    tracing::info!(
        address = %bound,
        environment = config.environment.as_str(),
        build = %version::build_id(),
        base_url = %config.site.base_url,
        database = backend,
        "listening"
    );

    // `into_make_service_with_connect_info` is what makes the peer address
    // available to the rate limiter. Without it every anonymous request has no
    // address to be keyed by, and the limiter quietly does nothing.
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("serving HTTP")?;

    tracing::info!("shutdown complete");
    Ok(())
}

/// Apply, verify, or ignore schema migrations according to policy.
pub async fn apply_migration_policy(
    config: &Config,
    db: &Database,
    policy: MigrationPolicy,
) -> Result<MigrationReport> {
    let pending = migrate::pending(db).await?;

    if pending.is_empty() {
        tracing::debug!("schema is up to date");
        return Ok(MigrationReport {
            backend: db.backend(),
            applied: Vec::new(),
            already_applied: Vec::new(),
        });
    }

    match policy {
        MigrationPolicy::VerifyOnly => anyhow::bail!(
            "{} migration(s) are pending and this is a production instance: \
             run `darkhold migrate` as its own step before starting the server \
             (pending: {})",
            pending.len(),
            pending.join(", ")
        ),
        MigrationPolicy::Ignore => {
            tracing::warn!(
                pending = pending.len(),
                "serving with a stale schema because --no-migrate was passed"
            );
            Ok(MigrationReport {
                backend: db.backend(),
                applied: Vec::new(),
                already_applied: Vec::new(),
            })
        }
        MigrationPolicy::Apply => {
            let report = db.migrate().await?;
            tracing::info!(
                applied = report.applied.len(),
                migrations = ?report.applied,
                "migrations applied"
            );
            let _ = config;
            Ok(report)
        }
    }
}

/// Assemble the router with the full middleware stack.
///
/// Order is not incidental. Reading from the inside out:
///
/// ```text
/// handlers
///   ← rate limit      needs the session, so it sits inside session loading
///   ← CSRF            needs the session
///   ← session load    attaches SessionUser, or leaves the request anonymous
///   ← body limit      rejects an oversized body before it is parsed
///   ← timeout
///   ← CORS
///   ← security headers
///   ← request context outermost, so nothing escapes the request id
/// ```
///
/// One cost worth naming: because the limiter runs after session loading, a
/// flood that carries session cookies performs one indexed lookup per request
/// until its address bucket trips. The bucket bounds that, and the alternative —
/// limiting before we know who is asking — would give every account behind a
/// shared address the same allowance.
pub fn build_router(state: AppState) -> Router {
    // Families exist from boot, not from the first event: a counter that appears after traffic is one a
    // dashboard cannot graph across a restart.
    crate::metrics::register();
    let config = state.config().clone();
    let cors = build_cors(&config);

    // Routes that are authenticated and state-changing.
    let account_routes: Router<AppState> = Router::new()
        .merge(module_mount(
            &state,
            "auth",
            routes::auth::router(),
            RouteClass::Auth,
        ))
        .merge(module_mount(
            &state,
            "pseuds",
            routes::pseuds::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "settings",
            routes::settings::router(),
            RouteClass::Write,
        ))
        // §11.11a succession. Its two read doors are public on purpose: the reader who needs the
        // document may be holding a dead link from another instance and cannot log in here.
        .merge(module_mount(
            &state,
            "succession",
            routes::succession::router(),
            RouteClass::Default,
        ))
        // §13's account archive (M45-39 phase 2): the thing a succession export URL points at.
        .merge(module_mount(
            &state,
            "archive",
            routes::archive::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "works",
            routes::works::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "collaborators",
            routes::collaborators::router(),
            RouteClass::Write,
        ))
        // M45-33 — specialist matchmaking. Under the collaborators gate because it is the same
        // question one step earlier: who works on this work, and who asked them to.
        .merge(module_mount(
            &state,
            "collaborators",
            routes::specialists::router(),
            RouteClass::Write,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::verify_csrf,
        ));

    let api: Router<AppState> = Router::new()
        // Roadmap participation (M45, §44). These were nested into the OUTER router at `/api/v1`, one `.nest` per
        // router — and a router keeps only the last `nest` for a prefix, so the arena and the suggest door were
        // unreachable (`GET /api/v1/roadmap/arena` → a bodiless 404) while the public board next door answered. They
        // belong in `api`, which is the router that is actually nested at `/api/v1`, and one test now requests the
        // arena through HTTP rather than trusting the route table.
        .merge(module_mount(
            &state,
            "roadmap",
            routes::roadmap::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "roadmap",
            routes::roadmap::admin_router(),
            RouteClass::Write,
        ))
        // What this instance hosts, and whose law it names (M45-54). Public: a rights-holder who cannot read the
        // policy without an account has not been told anything.
        .merge(module_mount(
            &state,
            "content_policy",
            routes::policy::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "meta",
            routes::meta::router(),
            RouteClass::Default,
        ))
        // Public catalogue metadata for syndicated works; body text is added only at trust 2 (M74-01).
        .merge(module_mount(
            &state,
            "supply",
            routes::syndicated_catalogue::router(),
            RouteClass::Default,
        ))
        // Tagging a work: the writers `tag_assertions` was built for and nothing called (M70-13's class B). On the `taxonomy`
        // module, because a tag is a taxonomy node and an instance that switched the taxonomy off must not keep a door that
        // adds nodes to works.
        .merge(module_mount(
            &state,
            "taxonomy",
            routes::tag_assertions::router(),
            RouteClass::Write,
        ))
        // The catalogue's own facets and a fandom's declared neighbours (M45-28, M64-08).
        //
        // These declared their paths WITH the `/api/v1` prefix and were merged into the ROOT router, which works — the doors
        // answer — but makes the OpenAPI document claim a path that already carries the prefix its `servers` entry supplies, so a
        // client resolving it asks for `/api/v1/api/v1/facets`. The table also stopped being a description of the API and became a
        // description of where each router happens to be mounted. The prefix now lives in one place, the `nest` below.
        .merge(classified(
            routes::facets::router(),
            RouteClass::Default,
            &state,
        ))
        .merge(classified(
            routes::author_similar::router(),
            RouteClass::Default,
            &state,
        ))
        .merge(classified(
            routes::fandom_graph::router(),
            RouteClass::Default,
            &state,
        ))
        .merge(classified(
            routes::tag_cross_fandom::router(),
            RouteClass::Default,
            &state,
        ))
        // The catalogue is core (§59.2): a page must be able to ask why it is empty.
        .merge(classified(
            routes::modules::router(),
            RouteClass::Default,
            &state,
        ))
        // Reader routes are reachable with no session at all, so they carry the
        // default class rather than the writers' tighter allowance.
        .merge(module_mount(
            &state,
            "works",
            routes::works::read_router(),
            RouteClass::Default,
        ))
        // Reading progress, ratings, history, notes and typography. A visitor
        // may reach none of these without a session, so they live under the
        // writers' subtree with the Write class.
        .merge(module_mount(
            &state,
            "reading",
            routes::reading::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "reading",
            routes::reading::authed_router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "dnf",
            routes::dnf::router(),
            RouteClass::Search,
        ))
        // Positivity filter: the author's own defaults, per-work policy and
        // inbox. Session-scoped like the library: every route needs one and
        // most write, so the whole tree sits under the writers' class.
        .merge(module_mount(
            &state,
            "feedback",
            routes::feedback::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "import_claims",
            // M45-42: claiming a metadata row. Its own module because it is the only door that changes who owns a work
            // without the owner acting, so an instance that does not want claims can switch it off.
            routes::claims::router(),
            RouteClass::Default,
        ))
        // M45-55: the forms this instance publishes, the reasons templates its reviewers write from, and the operator's
        // audited subject-access read.
        .merge(module_mount(
            &state,
            "compliance_tooling",
            routes::compliance::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "search",
            routes::search::router().merge(routes::inbox_proxy::router()),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "discovery",
            // M64-01's surface registry rides the discovery module: its algorithms are the recommendation
            // strategies this module resolves, and a second module gate would gate the same feature twice.
            routes::discovery::router()
                .merge(routes::surfaces::router())
                .merge(routes::gravity_dial::router())
                // M45-40's lenses ride discovery too: a lens is one recommendation order, published, and it reads the
                // same catalogue the strategies here read. A second gate would gate the same feature twice.
                .merge(routes::lens::router()),
            RouteClass::Default,
        ))
        // §16.10a: the draw. Default class, like discovery: two reads and one
        // write, all gated on a session inside the handlers.
        .merge(module_mount(
            &state,
            "draw",
            routes::draw::router(),
            RouteClass::Default,
        ))
        // Items 14, 27 and 33 of the 100-idea audit. Default class: the router carries one
        // per-reader read (item 14, gated inside its handler by RequireSession) and two
        // reads over public rows. Classing the whole tree as Read would understate the
        // per-reader one; classing it as Write would make two public reads require a
        // session the router does not actually demand.
        .merge(module_mount(
            &state,
            "reader_surface",
            routes::reader_surface::router(),
            RouteClass::Default,
        ))
        .merge(classified(
            routes::story_lists_containing::router(),
            RouteClass::Default,
            &state,
        ))
        .merge(classified(
            routes::story_also_enjoyed::router(),
            RouteClass::Default,
            &state,
        ))
        .merge(classified(
            routes::story_engagement_overlap::router(),
            RouteClass::Default,
            &state,
        ))
        // Item 1 of the 100-idea audit. Its own merge, because `classified` takes ONE
        // tree: passing two routers to it was a four-argument call to a three-argument
        // function. Default class rather than Read, because the handler is gated by
        // RequireSession and the store is a single indexed lookup by account.
        .merge(module_mount(
            &state,
            "continue_reading",
            routes::continue_reading::router(),
            RouteClass::Default,
        ))
        // Gap C step 5 — author-only pre-read reports. Write class because the router
        // carries a DELETE (provider withdrawal); §32.6's "never on the public work page"
        // is enforced inside the handlers, not by the route class.
        .merge(module_mount(
            &state,
            "preread",
            routes::preread::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "arena",
            routes::arena::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "quiz",
            routes::quiz::router(),
            RouteClass::Default,
        ))
        // The tasting menu (§49.5). `Write` rather than `Default` because
        // `POST /tasting/respond` mutates the reader's taste weights, and the
        // class is what the rate limiter reads: a calibration queue a reader can
        // be rate-limited out of is a queue they abandon, and a queue they can
        // hammer is a way to move their own profile without reading anything.
        .merge(module_mount(
            &state,
            "tasting",
            routes::tasting::router(),
            RouteClass::Write,
        ))
        // Imported taste signals (§49.6–§49.8, M45-20), in their own module rather than inside `tasting`: a reader
        // bringing a history they already have is portability, not a calibration quiz, and `tasting` is opt-in by
        // design. `Write` for the same reason the tasting menu is: an import moves the reader's weights, so the
        // limiter's class has to be the one that costs.
        .merge(module_mount(
            &state,
            "taste_import",
            routes::taste_import::router(),
            RouteClass::Write,
        ))
        // Taste health (§0.4.1, §16.19): the per-work vector's producer, writer and reader, and the reader's probe.
        // Not inside `tasting` or `quiz`, both of which are per-reader opt-ins: a work's vector is instance data that
        // every ranking reads, so it cannot sit behind one reader's toggle.
        .merge(module_mount(
            &state,
            "taste_health",
            routes::taste_health::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "taste_notifications",
            routes::taste_notify::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "media_resilience",
            routes::media_resilience::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "curator",
            routes::curator::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "mirror_admin",
            routes::mirror_admin::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "author_media",
            routes::author_media::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "media_health",
            routes::media_health::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "vanguard",
            routes::vanguard::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "discovery",
            routes::morning::router(),
            RouteClass::Default,
        ))
        // M69-21: the saved filter's public life. Mounted on the `library` module, because a saved filter IS a library
        // object — an instance that switched the library off must not keep a door that returns a reader's shelves.
        .merge(module_mount(
            &state,
            "library",
            routes::saved_filters::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "roadmap",
            routes::roadmap::read_router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "browse",
            routes::browse::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "directory",
            routes::directory::router(),
            RouteClass::Default,
        ))
        // M57: the metadata exchange (spec §11.17). Classed as a writer because
        // `POST /exchange/signals` is a write and the limiter's class is per
        // router, not per route — the two GETs ride along under the stricter
        // class rather than being split out, which is the conservative
        // direction. The opt-in is enforced in the handlers, not here: a
        // disabled exchange must answer 404, and a route that is not mounted
        // would answer 404 for a different reason (no such path), which would
        // make the two indistinguishable to a test.
        .merge(module_mount(
            &state,
            "exchange",
            routes::exchange::router().merge(routes::exchange_admin::router()),
            RouteClass::Write,
        ))
        // The reader's library: shelves, bookmarks, private tags, reading
        // statuses, saved views, storage and the update check. Every route
        // needs a session and most of them write, so the whole tree sits under
        // the writers' class rather than being split for the two reads.
        .merge(module_mount(
            &state,
            "library",
            routes::library::router(),
            RouteClass::Write,
        ))
        // M63-14 — a saved view as a feed. Same module gate as the views it
        // renders, so a build with `library` off has no feeds either, and the
        // same `LibraryRead` scope from inside the handlers.
        .merge(module_mount(
            &state,
            "library",
            routes::feeds::router(),
            RouteClass::Default,
        ))
        // The public catalogue: metadata-only search across every source. A read
        // class because it touches no session and no writer's row — see the
        // module docs for why that is safe while library_items stays metadata-only.
        .merge(module_mount(
            &state,
            "catalogue",
            routes::catalogue::router(),
            RouteClass::Search,
        ))
        // M45-32 — the trend radar: aggregate arrival counts, so an event can be timed against a fandom
        // that is actually arriving. Public, and inside the catalogue gate: with no catalogue there is
        // nothing to count.
        .merge(module_mount(
            &state,
            "catalogue",
            routes::trends::router(),
            RouteClass::Default,
        ))
        // M45-37 — stable identifiers: identity over location. Public reads (an ISBN on a work is a
        // catalogue claim), contributor writes, and the same catalogue gate as the rows it identifies.
        .merge(module_mount(
            &state,
            "catalogue",
            routes::identifiers::router(),
            RouteClass::Write,
        ))
        // M45-34 — fic-finder bounties. Reads are public (an offer nobody can see is answered by nobody); the
        // writes that move credits are session-scoped and asker-only inside the handlers.
        .merge(module_mount(
            &state,
            "collaborators",
            routes::finder::router(),
            RouteClass::Write,
        ))
        // M70-01 — orphaning: the work stays online, the author link goes. Session-scoped; ownership is checked
        // inside the handler, and a stranger gets the same answer as for a work that does not exist.
        .merge(module_mount(
            &state,
            "catalogue",
            routes::orphan::router(),
            RouteClass::Write,
        ))
        // M70-02 — whole-work reading: chapter spans and the reader's place inside them. Public, because reading a
        // published work is public; the conversion it exposes is the domain's, not a second implementation.
        .merge(module_mount(
            &state,
            "catalogue",
            routes::whole_work::router(),
            RouteClass::Default,
        ))
        // M70-07 — Marked for Later: a private queue of works to read. Session-scoped doors only; the read is
        // `/me/...` because there is no such thing as somebody else's queue.
        .merge(module_mount(
            &state,
            "library",
            routes::marked_for_later::router(),
            RouteClass::Write,
        ))
        // Row 413 — reading lists: gravity's imported user-list shape behind darkhold's noun. The module
        // is `library` (reading is part of the library), and every gate stays in the service.
        .merge(module_mount(
            &state,
            "library",
            routes::reading_lists::router(),
            RouteClass::Write,
        ))
        // M70-05 — collection tags: what a collection is FOR. They never reach a work (no work_tags write, no
        // work-facing read), which is what keeps a challenge tag out of that tag's search results and taste vectors.
        .merge(module_mount(
            &state,
            "events",
            routes::collection_tags::router(),
            RouteClass::Write,
        ))
        // M69-20 — tag scripts: a kept set of assertions applied while browsing. Its own module mount because it is a tagging
        // tool with its own off switch, not a part of collection tags (which never reach a work at all).
        .merge(module_mount(
            &state,
            "taxonomy",
            routes::tag_scripts::router(),
            RouteClass::Write,
        ))
        // M69-18 — trope coverage: advisory, and silent until an operator switches it on (the route answers 404 with the
        // switch off, so the mount is unconditional and the decision lives in `taxonomy.trope_coverage`).
        .merge(module_mount(
            &state,
            "taxonomy",
            routes::trope_coverage::router(),
            RouteClass::Write,
        ))
        // M63-37 — per-source engagement as each archive reports it. A door because the scrapers that read the numbers are not in
        // this binary.
        .merge(module_mount(
            &state,
            "catalogue",
            routes::source_engagement::router(),
            RouteClass::Write,
        ))
        // M63-32 — the operator's tag-inference pass and its coverage report.
        .merge(module_mount(
            &state,
            "taxonomy",
            routes::tag_inference::router(),
            RouteClass::Write,
        ))
        // M70-06 — the reader's own stylesheet. CSS only, and `reader_skin::check` refuses @import, remote url(),
        // stylesheet code paths and `</style` before anything is stored.
        .merge(module_mount(
            &state,
            "reader_surface",
            routes::reader_skin::router(),
            RouteClass::Write,
        ))
        // M70-09 — extension documents. Authoring and importing are one request, so there is one validator:
        // `extension_document::parse`.
        .merge(module_mount(
            &state,
            "marketplace",
            routes::extension_documents::router(),
            RouteClass::Write,
        ))
        // §58's supply surface (M45-25): keystone authors, droughts, and the
        // routing a reader opts into. Write class — every door needs a session,
        // and routing creates a row the patronage pays against.
        .merge(module_mount(
            &state,
            "supply",
            routes::supply::router(),
            RouteClass::Write,
        ))
        // §58.6's welcome rota (M45-26): a reader takes one work and owes it a first
        // comment in 72 hours. Write class — taking one creates a row, and closing one
        // reads the comment that evidences it.
        .merge(module_mount(
            &state,
            "welcome",
            routes::welcome::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "wip_adoption",
            routes::wip_adoption::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "finishers",
            routes::finishers::router(),
            RouteClass::Default,
        ))
        // The recommendation engines over a filtered catalogue (M63-01). The
        // search class rather than the default one: it ranks a pool of up to 500
        // rows with every enabled strategy, which is the heaviest read in the
        // application. It is not public — every strategy reads the caller's own
        // history, so it needs a session.
        .merge(module_mount(
            &state,
            "rec_run",
            routes::rec_run::router(),
            RouteClass::Search,
        ))
        // The job queue: a caller's own jobs, and the cancel action.
        .merge(module_mount(
            &state,
            "jobs",
            routes::jobs::router(),
            RouteClass::Write,
        ))
        // Imports, the source catalogue, the library and source credentials.
        // A write class rather than a read class even for the reads: every one
        // of these is scoped to the caller and the preview may reach out to a
        // source, so they are not cheap shared reads.
        .merge(module_mount(
            &state,
            "imports",
            routes::imports::router(),
            RouteClass::Write,
        ))
        // Exports: a reader's own files, and the token-addressed download that
        // needs no session because the token is the credential.
        .merge(module_mount(
            &state,
            "exports",
            routes::exports::authed_router(),
            RouteClass::Export,
        ))
        .merge(module_mount(
            &state,
            "exports",
            routes::exports::router(),
            RouteClass::Default,
        ))
        // The operator surface. Gated on configuration inside the handlers,
        // because "who is an operator" is a decision about an account and not
        // about a route tree.
        .merge(module_mount(
            &state,
            "jobs",
            routes::jobs::admin_router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "imports",
            routes::imports::admin_router(),
            RouteClass::Write,
        ))
        .merge(account_routes)
        // Account permission statement (M27). Write class: session-scoped mutation.
        .merge(module_mount(
            &state,
            "account_permissions",
            routes::account_permissions::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "rating_integrity",
            routes::rating_integrity::router(),
            RouteClass::Default,
        ))
        // CTA marks (spec §42.2) — curators record whether a work carries its
        // own CTA. Write class: mark and retract mutate; list is read but
        // should be authenticated (who marked what).
        .merge(module_mount(
            &state,
            "cta",
            routes::cta::router(),
            RouteClass::Write,
        ))
        // Retention administration (M59 / spec §11.15). Operator-only, and the
        // gate 404s a non-operator, so it is registered as an ordinary write
        // route: the route's own extractor does the authorising and nothing
        // above it needs to know the policy exists.
        .merge(module_mount(
            &state,
            "retention",
            routes::retention::router(),
            RouteClass::Write,
        ))
        // The reader-facing half of §5, amendment §5. Merged rather than nested
        // under the admin retention router because these are reader routes: the
        // gate is `retention_governance.proposal_min_trust`, not an operator
        // check, and `require_operator` would be the wrong extractor for a
        // reader who has earned trust.
        .merge(module_mount(
            &state,
            "retention_proposals",
            routes::retention_proposals::router(),
            RouteClass::Write,
        ))
        // §11.15b's request and status. `Write` for the whole router, following
        // `retention_proposals` above: a router gets ONE class, and this pair
        // contains a POST that starts a job against a third-party site, which is
        // the class that matters. The GET rides the stricter limit, which is the
        // right way round for a reader polling a fetch they just asked for.
        .merge(module_mount(
            &state,
            "reader_body_copies",
            routes::reader_body_copies::router(),
            RouteClass::Write,
        ))
        // The operator's half of the proposal lifecycle (plan E.2). Same router
        // as the reader's four, disjoint paths; the gate differs per handler,
        // so it cannot be expressed by the mount.
        .merge(module_mount(
            &state,
            "retention_proposal_admin",
            routes::retention_proposal_admin::operator_router(),
            RouteClass::Write,
        ))
        // M45-51. Reader-scoped: both routes read the session and take no path
        // parameter, so there is no operator variant to mount (see the module docs).
        .merge(module_mount(
            &state,
            "erasure",
            routes::erasure::router(),
            RouteClass::Write,
        ))
        // The operator's trigger for the settlement pass. The pass itself is
        // also a scheduled job, and both call the same function, so the button
        // and the overnight run are provably the same thing.
        .merge(module_mount(
            &state,
            "retention_settle",
            routes::retention_settle::router(),
            RouteClass::Write,
        ))
        // Recommendation transparency (M29): "why am I seeing this" explanations.
        .merge(module_mount(
            &state,
            "recommendation_transparency",
            routes::recommendation_transparency::router(),
            RouteClass::Default,
        ))
        // Taxonomy (nodes, aliases, tags) — M10. Every route needs a session and
        // most write, so it sits under the writers' class.
        .merge(module_mount(
            &state,
            "taxonomy",
            routes::taxonomy::router(),
            RouteClass::Write,
        ))
        // Community trope proposals (M45-77): public reads and gated writes.
        .merge(module_mount(
            &state,
            "taxonomy",
            routes::trope_proposals::router(),
            RouteClass::Write,
        ))
        // The vocabulary as a document (T2.1): public, read-only, no session — the other site has none.
        .merge(module_mount(
            &state,
            "taxonomy_export",
            routes::taxonomy_export::router(),
            RouteClass::Default,
        ))
        // Audience warmth panel (spec §41.2).
        .merge(module_mount(
            &state,
            "audience",
            routes::audience::router(),
            RouteClass::Default,
        ))
        // Community (comments, forums, groups, messaging, blocks) — M12 groundwork.
        // Every route needs a session and most write, so writers' class.
        .merge(module_mount(
            &state,
            "community",
            routes::community::router(),
            RouteClass::Write,
        ))
        // Work discussion modes, reaction bar, linked topics (spec 35.1, M31).
        .merge(module_mount(
            &state,
            "work_discussion",
            routes::work_discussion::router(),
            RouteClass::Write,
        ))
        // Typed votes, budgets, meta-moderation and karma (spec 35.2, M32).
        // Writers' class: every route here needs a session, and the reads are
        // per-viewer because the transparency tier depends on who is asking.
        .merge(module_mount(
            &state,
            "typed_votes",
            routes::typed_votes::router(),
            RouteClass::Write,
        ))
        // Spoilers, content warnings, drafts, scheduled posts, readability
        // (spec 35.4, M34).
        .merge(module_mount(
            &state,
            "spoilers",
            routes::spoilers::router(),
            RouteClass::Write,
        ))
        // Thread modes: reading groups, critique circles, wiki pins, prompts
        // (spec 35.3, M33). Same writers' class as typed votes.
        .merge(module_mount(
            &state,
            "thread_modes",
            routes::thread_modes::router(),
            RouteClass::Write,
        ))
        // Moderation and community health (spec 35.5, M35): sanctions,
        // slow mode, federation scope, featured posts.
        .merge(module_mount(
            &state,
            "moderation",
            routes::moderation::router(),
            RouteClass::Write,
        ))
        // Events (collections, challenges, requests, wishlists, events) — M13.
        .merge(module_mount(
            &state,
            "events",
            routes::events::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "exchanges",
            routes::exchanges::router(),
            RouteClass::Write,
        ))
        // One-click admin actions with a linked inverse — W7 task 3.
        .merge(module_mount(
            &state,
            "admin_actions",
            routes::admin_actions::router(),
            RouteClass::Write,
        ))
        // Governance (reports, moderation, sanctions, appeals, trust) — M14.
        .merge(module_mount(
            &state,
            "governance",
            routes::governance::router()
                .merge(routes::identity_admin::router())
                // GS-5 — the jury's doors. Merged beside governance because every path hangs off a report's review task.
                .merge(routes::jury::router()),
            RouteClass::Write,
        ))
        // Economy (credits, fair queues, bounties, billing) — M15.
        .merge(module_mount(
            &state,
            "economy",
            routes::economy::router(),
            RouteClass::Default,
        ))
        // Marketplace (listings, commissions, extensions, webhooks, gallery) — M16.
        .merge(module_mount(
            &state,
            "marketplace",
            routes::marketplace::router(),
            RouteClass::Default,
        ))
        // Curator-submitted source adapters (submit, queue, reviews) — M45-57, §55.
        .merge(module_mount(
            &state,
            "source_adapters",
            routes::source_adapters::router(),
            RouteClass::Default,
        ))
        // Personal concierge (queues, sessions, WIP watches) — M45-22, §54.
        .merge(module_mount(
            &state,
            "concierge",
            routes::concierge::router(),
            RouteClass::Default,
        ))
        // Translation pipeline — M17.
        .merge(module_mount(
            &state,
            "translation",
            routes::translation::router(),
            RouteClass::Default,
        ))
        // Public API, bots, feeds, push, AI — M18.
        .merge(module_mount(
            &state,
            "external",
            routes::external::router(),
            RouteClass::Default,
        ))
        // The OpenAPI document, generated from the declared route table.
        .merge(module_mount(
            &state,
            "openapi",
            routes::openapi::router(),
            RouteClass::Default,
        ))
        // Administration — M19.
        .merge(module_mount(
            &state,
            "admin",
            routes::admin::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "admin_discovery",
            routes::admin_discovery::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "admin_fixity",
            routes::admin_fixity::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "operator_hit_rate",
            routes::operator_hit_rate::router(),
            RouteClass::Default,
        ))
        // The experiment sweep is not an extension: it acts on the ranking every instance has, and gating it behind a module
        // would mean the platform could promote experiments on a surface it cannot rank.
        .merge(routes::experiment_sweep::router())
        // M45-76 — the lifecycle sweep is an estate-wide operator door, so it belongs in the `/api/v1`
        // nest rather than under `/operator`, whose subtree swallowing is recorded in docs/known-gaps.md.
        .merge(routes::work_lifecycle::router())
        // A work's cast is part of the work, not an extension: the store has had characters and relationships since 0127
        // and no door could read them (M70-13).
        .merge(routes::characters::router())
        .merge(routes::suggestions::router())
        .merge(routes::leakage::router())
        .merge(routes::coordinates::router())
        // M70-13: repairing a work card's counters. Incremental bumps drift; this is the operator's recompute.
        .merge(routes::quality::router())
        .merge(routes::work_metrics::router())
        // M70-13: the exclusion registry a fork guard reads and nothing could write.
        .merge(routes::exclusions::router())
        .merge(routes::canon::router())
        .merge(routes::preservation::router())
        // M16-06: the sandbox's only caller. Inside the `/api/v1` nest, not beside `facets`: running untrusted code needs the session
        // middleware (a caller must be known before it can be an operator) and CSRF, which the nest carries and the page router does not.
        .merge(routes::sandbox::router())
        // M16-07: the review workflow. Inside the `/api/v1` nest for the same reason the sandbox is — it needs a session before it can
        // ask whether the caller is an operator.
        .merge(routes::extension_review::router())
        .merge(routes::extension_dispatch::router())
        // M16-08: installing, rating and reviewing. Inside the nest because every door needs a session (the acting pseud is the scope),
        // and the read-only ratings door needs one too: it is the only place a package's install count is published.
        .merge(routes::gallery::router())
        .merge(routes::webhook_ops::router())
        .merge(routes::themes::router())
        .merge(routes::affinity::router())
        .merge(routes::taste::router())
        .merge(routes::taste_proposals::router())
        .merge(routes::peering::router())
        .merge(routes::passport::router())
        .merge(routes::tombstones::router())
        .merge(routes::mirroring::router())
        .merge(routes::media_rescue::router())
        .merge(routes::evacuation::router())
        // M16-11: the paid marketplace. Inside the nest for the same reason as the rest: capture and refund are operator doors, and the
        // session middleware is what knows whether the caller is one.
        .merge(routes::payments::router())
        .merge(module_mount(
            &state,
            "flows",
            routes::flows::router(),
            RouteClass::Default,
        ))
        // Separate `classified` rather than a second router in the merge above: the two
        // views are both `Default`, and one `classified` call takes exactly one router.
        // Merging them would have put the metric behind the economy view's classification
        // by accident, which is the kind of wiring error that no test notices until a
        // request is rate-limited against the wrong bucket.
        .merge(module_mount(
            &state,
            "north_star",
            routes::north_star::router(),
            RouteClass::Default,
        ))
        // M21 skeleton — spec revision 2026-09-14: monetization, gifts,
        // content subscriptions, saved-search alerts, ai_training assertion.
        .merge(module_mount(
            &state,
            "monetization",
            routes::monetization::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "monetization",
            routes::monetization::read_router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "monetization",
            routes::monetization::gifts_router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "monetization",
            routes::monetization::transparency_router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "subscriptions",
            routes::subscriptions::router(),
            RouteClass::Write,
        ))
        .merge(module_mount(
            &state,
            "subscriptions",
            routes::subscriptions::ai_training_router(),
            RouteClass::Write,
        ))
        // Generalized media — M22 (spec §32). Query doors are public reads;
        // eligibility is applied inside the bodies. Actor and collection
        // mutations are writer-class; sessions and scopes arrive with bodies.
        .merge(module_mount(
            &state,
            "media",
            routes::media::router(),
            RouteClass::Default,
        ))
        .merge(module_mount(
            &state,
            "media",
            routes::media::write_router(),
            RouteClass::Write,
        ))
        // TTS narration (M26 / spec §32.5). Edition reads are public;
        // requesting a narration requires a session.
        .merge(module_mount(
            &state,
            "narration",
            routes::narration::router(),
            RouteClass::Write,
        ))
        // Creator dashboard (M24 / spec §32.3, §24.3). Session-scoped: the
        // aggregates are about the acting pseud's own works, banded so a small
        // count cannot name a reader.
        .merge(module_mount(
            &state,
            "dashboard",
            routes::dashboard::router(),
            RouteClass::Default,
        ))
        // Trust-gated analytics. Every capability is authorised by the
        // registry rather than by a per-route check, so this door and the
        // list at `/me/analytics` can never disagree.
        .merge(module_mount(
            &state,
            "analytics",
            routes::analytics::router(),
            RouteClass::Default,
        ))
        // Decision service (M30 / spec §34).
        .merge(module_mount(
            &state,
            "decision_service",
            routes::decision_service::router(),
            RouteClass::Default,
        ))
        // Controlled digital lending (M25 / spec §32.4). All endpoints require
        // a session: borrower identity is needed to grant or revoke a loan.
        .merge(module_mount(
            &state,
            "lending",
            routes::lending::router(),
            RouteClass::Write,
        ))
        // Derivative pipeline — §32.4. Session-scoped reads plus enqueue
        // writes; actual building happens in the worker.
        .merge(module_mount(
            &state,
            "derivative",
            routes::derivative::router(),
            RouteClass::Write,
        ))
        // Notifications inbox — §5.5. Session-scoped reads plus idempotent
        // mark-read writes; rows are produced by replies, sales and gifts.
        .merge(module_mount(
            &state,
            "notifications",
            routes::notifications::router(),
            RouteClass::Write,
        ))
        // **CSRF for everything in `api`, not just `account_routes`.** This layer used to sit only on
        // `account_routes` (the auth/pseud subtree), so every write merged into `api` — a bookmark, a kudos, a
        // comment, a reading position — accepted the session cookie alone. `verify_csrf` skips a request with no
        // `SessionUser` in the extensions, which is exactly what a missing mount looks like, so the hole was
        // silent: the guard ran nowhere and refused nothing. Measured by `m66_gs3_guest_pseudonym`'s
        // `a_cookie_alone_cannot_write`, which created a bookmark from a bare cookie jar (201) before this.
        //
        // Order: `load_session` is added LAST, so it is the outermost layer and the extension exists by the time
        // this one runs. Reversing them would restore the silent skip with the layer apparently in place.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::verify_csrf,
        ))
        // Session loading wraps everything under /api/v1 so that the CSRF layer
        // and the limiter installed per subtree can both see who is asking.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::load_session,
        ));

    let health = module_mount(
        &state,
        "health",
        routes::health::router(),
        RouteClass::Default,
    );

    let router: Router<AppState> = Router::new()
        .merge(health)
        // Federation: instance themes, ActivityPub inbox/outbox, similarity — M36.
        // Merged at the root level (not under /api/v1) so ActivityPub endpoints
        // are reachable at /federation/inbox, /federation/actor, etc.
        .merge(module_mount(
            &state,
            "federation",
            // Its own session loading, like the reader pages: this mount is merged at the root, so
            // the `/api/v1` layer that loads the session does not reach it, and every authenticated
            // federation route — the instance theme, its schedule, peers — answered 401 to a reader
            // who was logged in. Anonymous requests stay anonymous; the extractors decide.
            routes::federation::routes().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
            RouteClass::Default,
        ))
        // The reading surface: **server-rendered HTML** (spec §8.5). Also at
        // the root, because a page is not an API response -- and it must be
        // merged rather than nested, or the reader's URL would carry the
        // `/api/v1` prefix that belongs to the JSON the SPA fetches.
        //
        // Merged BEFORE the fallback, so the server answers the reader's URL
        // and the SPA shell never sees it. The site's links to the reader are
        // real links, which is what "the chapter navigation is a real link,
        // not a fetch" asks for.
        //
        // **Its own session loading.** The session middleware wraps the
        // `/api/v1` subtree, and this route is not in it -- so without its
        // own the reader page would answer every signed-in reader as an
        // anonymous one, and the position save would silently do nothing.
        // That is the kind of fault that looks like a working feature: the
        // page renders, the form posts, the redirect comes back, and nothing
        // was recorded.
        // The reader page belongs to the `reading` extension: an instance that
        // switches reading off must lose the page and the API together, or the
        // page would render a story nobody can make progress in.
        .merge(module_mount(
            &state,
            "reading",
            routes::reader_page::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
            RouteClass::Default,
        ))
        // The landing page, rendered as a document (ADR 0006). At the root and before the fallback, with its own
        // session loading for the same reason the reader has it: without the layer a signed-in reader would be
        // answered as a stranger and never redirected to discovery.
        .merge(
            routes::landing_page::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
        )
        // The operator overview is a document, not an API route: mounted on the root router with the other ADR 0006
        // pages, before the SPA fallback, so `/admin` is the page rather than an application shell.
        .merge(
            routes::admin_overview::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
        )
        // The sitemap (M71-16). No session layer: the file a crawler gets must be the file everyone gets, which is why
        // its audience is `Anonymous` rather than a `MaybeSession` nobody reads.
        .merge(routes::sitemap::router())
        // The work page (ADR 0006, M71-20): the most-linked page on an archive, as a document. Registered before the
        // SPA fallback so `/works/{id}` is HTML for a reader, a crawler and a preview; the application keeps the routes
        // that are only meaningful with a session.
        .merge(
            routes::work_page::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
        )
        // Search results as a document (ADR 0006, M71-20): an anonymous reader gets the same hits the JSON door
        // returns as HTML before script; a signed-in reader is handed the SPA by the handler. Registered before the
        // fallback so the document is what a crawler and a link preview see.
        .merge(
            routes::search_page::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
        )
        // A series' page (ADR 0006, M71-20): a shared series URL is a document in the author's order, read from the
        // content-family series tables before the SPA fallback.
        .merge(
            routes::series_page::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
        )
        // A collection's page (ADR 0006, M71-20): a shared shelf is a document, using the events collection model and
        // the same work gate as the work page. Registered before the fallback so a link preview gets content.
        .merge(
            routes::collection_page::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
        )
        // An author's page (ADR 0006, M71-20): work-page bylines already point here. The handler is a document so the
        // link a reader copies is the page a crawler sees, and it reuses the search engine's visibility rule.
        .merge(
            routes::author_page::router().layer(middleware::from_fn_with_state(
                state.clone(),
                auth::load_session,
            )),
        )
        // A tag's page (ADR 0006, M71-20): the archive's second door, and the one a search result or a shared link
        // arrives at. Its listing comes from a query that already filters to published public works.
        .merge(routes::tag_page::router())
        // The OpenSearch description document (M69-25). At the root, because the
        // browser reads it as a URL it stores, not as an API call — and gated on
        // the `search` extension, because a document advertising a search that
        // this instance has switched off is an instruction to fail.
        .merge(module_mount(
            &state,
            "search",
            routes::opensearch::router(),
            RouteClass::Default,
        ))
        // M69-01 — the taste fingerprint at the root, like the OpenSearch document: another instance fetches it
        // with no session. Gated on the federation extension, because a peering invitation nobody can act on is
        // an instruction to fail.
        .merge(module_mount(
            &state,
            "federation",
            routes::well_known::router(),
            RouteClass::Default,
        ))
        // Every refusal under /api/ answers the estate's envelope, including the ones the framework emits
        // before a handler runs (M72-04). Installed after the API is merged so it sees every route.
        .nest("/api/v1", api)
        .layer(middleware::from_fn(crate::http::envelope_refusals))
        // `/metrics` is mounted on the ROOT router, not under `/api/v1`: a scraper asks `/metrics`, and the SPA
        // fallback below would otherwise answer it with HTML and a 200 (measured 2026-11-05 — a status-code
        // monitor called that "published").
        .merge(crate::metrics::router())
        // W6 §7.5 — the ATProto feed-generator method. At the root, in the `xrpc` namespace, and before the fallback:
        // measured, `/xrpc/…` was answered by the SPA with `404 text/html`, which a protocol consumer cannot tell from
        // a broken generator. Only this method is mounted — `/xrpc/anything-else` must still fall through to the SPA,
        // because a namespace that swallows unknown paths is a different bug than the one being fixed.
        .merge(routes::atproto_feed::router())
        .fallback(assets::serve)
        // `DefaultBodyLimit` and not `RequestBodyLimitLayer`, and the difference is measured: the tower-http layer wraps
        // the request body outside every route, so a route that sets its own ceiling can never raise it — the bundle
        // upload answered `413` for an 8.99 MB archive even with `DefaultBodyLimit::max(64 MiB)` on the route, because
        // this outer layer had already refused it. `DefaultBodyLimit` is an extension that the extractor reads, the
        // innermost one winning, which is exactly what a per-route ceiling needs. Every extractor-built handler keeps the
        // configured limit; the one route that carries an archive raises its own.
        .layer(DefaultBodyLimit::max(config.server.max_body_bytes))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            config.server.request_timeout,
        ))
        .layer(middleware::from_fn(add_trust_proxy_flag))
        .layer(middleware::from_fn_with_state(
            config.site.media_base.clone(),
            security_headers,
        ))
        // Added last, therefore outermost: nothing escapes correlation.
        .layer(middleware::from_fn(request_context));

    // CORS is only installed when origins are declared, so the default posture
    // is same-origin with no permissive layer involved at all.
    let router = match cors {
        Some(layer) => router.layer(layer),
        None => router,
    };

    router.with_state(state)
}

/// Declare a route tree's rate-limit class and install the limiter for it.
///
/// The class marker is inserted into the request extensions by a middleware
/// that runs before the limiter, so the limiter can read the class.
fn classified<S>(router: Router<S>, class: RouteClass, state: &AppState) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    let state = state.clone();
    router
        // Added first, therefore innermost: the limiter runs after the
        // Classified extension has been inserted by the layer below.
        .layer(middleware::from_fn_with_state(state, limiter::enforce))
        .layer(middleware::from_fn(
            move |mut request: Request, next: Next| async move {
                request.extensions_mut().insert(Classified(class));
                next.run(request).await
            },
        ))
}

/// Mount one extension's routes behind the extension host (§59.5).
///
/// The gate is a layer on the module's whole router, added before the rate-limit
/// classification so a disabled surface costs one match and never a limiter
/// decision. `id` is `&'static str` because it comes from the registry and ends
/// up in `AppError::ModuleUnavailable`, whose module field is static by design —
/// the refusal is a fixed sentence about a fixed id, not a formatted message.
fn module_mount<S>(
    state: &AppState,
    id: &'static str,
    router: Router<S>,
    class: RouteClass,
) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    // Snapshot the *instance* decision at mount: one process serves one instance, and
    // a config change is a restart.
    let on = state.modules().enabled(id);
    // The account layer is the one thing that cannot be snapshotted — a reader
    // switches a surface off while the process runs (M65-04). Only a `per_user` row
    // is theirs to change, and only with a session, so every other mount answers
    // without touching the database.
    let per_user = darkhold_domain::modules::find(id)
        .is_some_and(|row| row.toggle.is_per_user() && !row.is_planned());
    let gate_state = state.clone();
    let gated = router.layer(middleware::from_fn(move |request: Request, next: Next| {
        let state = gate_state.clone();
        async move {
            if !on {
                return crate::http::ApiError(darkhold_domain::AppError::ModuleUnavailable {
                    module: id,
                })
                .into_response();
            }
            // M45-47: a mechanism that declared a minimum activity is unavailable below
            // it — when the operator asked for that (`[modules] scale_aware`). The two
            // refusals are one sentence to a caller: `404 MODULE_UNAVAILABLE` either way,
            // because "not on this instance" and "not on an instance this small" are the
            // same answer to "can I use this". The scale is counted once per process.
            if state.config().modules.scale_aware
                && state.modules().dormant(id, state.scale().await)
            {
                return crate::http::ApiError(darkhold_domain::AppError::ModuleUnavailable {
                    module: id,
                })
                .into_response();
            }
            if per_user {
                if let Some(user) = request.extensions().get::<auth::SessionUser>() {
                    let account = user.account_id.to_string();
                    match darkhold_db::module_state::is_off(state.db(), &account, id).await {
                        Ok(true) => {
                            return crate::http::ApiError(
                                darkhold_domain::AppError::ModuleUnavailable { module: id },
                            )
                            .into_response();
                        }
                        // A failed read fails OPEN. The surface is on and one
                        // preference could not be read; turning a transient
                        // database error into a 404 on a whole surface reads to
                        // the reader as "the feature was removed".
                        Ok(false) => {}
                        Err(error) => {
                            tracing::warn!(
                                module = id,
                                "could not read the per-user module state: {error}"
                            );
                        }
                    }
                }
            }
            next.run(request).await
        }
    }));
    classified(gated, class, state)
}

/// Record whether a reverse proxy is trusted, for rate-limit keying.
///
/// This is a marker, not a decision: it copies configuration into the request
/// so that [`limiter::client_address`] can consult it without holding state.
async fn add_trust_proxy_flag(mut request: Request, next: Next) -> Response {
    let trusted = TRUST_PROXY.load(std::sync::atomic::Ordering::Relaxed);
    request.extensions_mut().insert(TrustProxy(trusted));
    next.run(request).await
}

/// Whether `X-Forwarded-For` may be believed. Fixed for the process lifetime.
static TRUST_PROXY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether `X-Forwarded-For` is currently believed.
///
/// Exists because the flag is process-wide, so a test that sets it must be able
/// to read it back: a hardcoded `false` on restore would clobber a legitimate
/// `true` left by a neighbour.
#[must_use]
pub fn current_trust_proxy() -> bool {
    TRUST_PROXY.load(std::sync::atomic::Ordering::Relaxed)
}

/// Publish the trust-proxy decision. Called once during startup, before the
/// listener is bound.
pub fn set_trust_proxy(trusted: bool) {
    TRUST_PROXY.store(trusted, std::sync::atomic::Ordering::Relaxed);
}

/// Cross-origin policy. Empty means same-origin only.
fn build_cors(config: &Config) -> Option<CorsLayer> {
    if config.server.cors_origins.is_empty() {
        return None;
    }

    let origins: Vec<HeaderValue> = config
        .server
        .cors_origins
        .iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();

    if origins.is_empty() {
        return None;
    }

    Some(
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::CONTENT_TYPE,
                header::ACCEPT,
                HeaderName::from_static("x-csrf-token"),
                HeaderName::from_static("idempotency-key"),
            ])
            .allow_credentials(true),
    )
}

/// Correlation and access logging.
pub async fn request_context(mut request: Request, next: Next) -> Response {
    let header_name = HeaderName::from_static("x-request-id");

    let request_id = request
        .headers()
        .get(&header_name)
        .and_then(|value| value.to_str().ok())
        .and_then(RequestId::sanitize)
        .unwrap_or_else(RequestId::generate);

    // Replace whatever arrived with our sanitised value, so a client cannot
    // inject newlines into the log through the header.
    if let Ok(value) = HeaderValue::from_str(request_id.as_str()) {
        request.headers_mut().insert(header_name.clone(), value);
    }
    request.extensions_mut().insert(request_id.clone());

    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let request_id_text = request_id.to_string();

    let span = tracing::info_span!(
        "request",
        method = %method,
        path = %path,
        request_id = %request_id_text
    );

    let echo = request_id_text.clone();
    // The route goes into a task-local as well as the span, because the error
    // path is reached from `IntoResponse`, which has no access to the request.
    let route = format!("{method} {path}");
    let response = with_request_id(request_id_text, async move {
        crate::http::with_route(route.clone(), async move {
            let started = Instant::now();
            let mut response = next.run(request).await;
            let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

            tracing::info!(
                status = response.status().as_u16(),
                latency_ms,
                "request completed"
            );

            if let Ok(value) = HeaderValue::from_str(&echo) {
                response.headers_mut().insert(header_name, value);
            }
            response
        })
        .await
    })
    .instrument(span)
    .await;

    response
}

/// Baseline security headers.
///
/// The CSP is deliberately expressed in terms the SPA build satisfies:
/// external module scripts from our own origin, styles from our own origin
/// plus inline style attributes (which Svelte uses for dynamic values), and no
/// object embedding or framing at all.
pub async fn security_headers(
    State(media_base): State<Option<String>>,
    request: Request,
    next: Next,
) -> Response {
    let hsts = request.extensions().get::<HstsFlag>().is_some();

    let mut response = next.run(request).await;
    let headers = response.headers_mut();

    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("geolocation=(), microphone=(), camera=(), payment=()"),
    );
    // The avatar lives on the estate's media host, so `img-src` names it when one is configured. A
    // hard-coded origin would be wrong for a darkhold that is not part of an estate, and a wildcard would
    // give up the point of the policy.
    let img_src = match media_base.as_deref() {
        Some(base) => format!("img-src 'self' data: {}", base.trim_end_matches('/')),
        None => "img-src 'self' data:".to_string(),
    };
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_str(&format!(
            "default-src 'self'; \
             {img_src}; \
             style-src 'self' 'unsafe-inline'; \
             script-src 'self'; \
             connect-src 'self'; \
             font-src 'self'; \
             form-action 'self'; \
             base-uri 'none'; \
             frame-ancestors 'none'; \
             object-src 'none'",
        ))
        // A media origin that cannot be a header value is a configuration fault, and the safe answer is the
        // strict policy rather than no policy.
        .unwrap_or_else(|_| HeaderValue::from_static("default-src 'self'")),
    );

    if hsts {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }

    response
}

/// Marker extension enabling HSTS on responses.
///
/// HSTS is only meaningful when the site is genuinely served over HTTPS, so it
/// is opt-in rather than blanket-applied: sending it from a plain-HTTP
/// development instance would poison the browser for that host.
#[derive(Debug, Clone, Copy)]
pub struct HstsFlag;

/// Resolve when the process is asked to stop.
///
/// Public because the worker uses it too, so `serve --with-worker` and
/// `darkhold worker` both stop on the same `SIGTERM`/`SIGINT` a container
/// runtime sends.
pub async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut stream) => {
                stream.recv().await;
            }
            Err(error) => {
                tracing::warn!(%error, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => tracing::info!("received interrupt"),
        () = terminate => tracing::info!("received terminate"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_never_auto_migrates() {
        let mut config = Config::development_defaults();
        config.environment = Environment::Production;
        let args = ServeArgs {
            no_migrate: false,
            with_worker: false,
        };
        assert_eq!(
            MigrationPolicy::for_config(&config, &args),
            MigrationPolicy::VerifyOnly
        );
    }

    #[test]
    fn development_applies_and_can_opt_out() {
        let config = Config::development_defaults();
        assert_eq!(
            MigrationPolicy::for_config(
                &config,
                &ServeArgs {
                    no_migrate: false,
                    with_worker: false
                }
            ),
            MigrationPolicy::Apply
        );
        assert_eq!(
            MigrationPolicy::for_config(
                &config,
                &ServeArgs {
                    no_migrate: true,
                    with_worker: false
                }
            ),
            MigrationPolicy::Ignore
        );
    }

    #[test]
    fn cors_is_absent_unless_origins_are_declared() {
        let config = Config::development_defaults();
        assert!(build_cors(&config).is_none());

        let mut config = config;
        config.server.cors_origins = vec!["https://darkhold.example".to_owned()];
        assert!(build_cors(&config).is_some());

        // Garbage origins must not silently produce a permissive policy.
        config.server.cors_origins = vec!["not a header value\n".to_owned()];
        assert!(build_cors(&config).is_none());
    }

    #[test]
    fn the_status_code_type_is_available_for_the_access_log() {
        // Guards against a refactor that drops the import used in the span.
        assert_eq!(StatusCode::OK.as_u16(), 200);
    }
}
