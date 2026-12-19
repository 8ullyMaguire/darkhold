# Darkhold: Complete Implementation Specification

**North star:** maximise the amount of quality fanfiction the operator would actually enjoy reading.
The specification is the means; that sentence is the end. (Ascend, the build site, has the narrower
target: quality progression-fantasy fiction *with a system*.)

This is a dependency-ordered specification for building the entire platform—not a prototype. It defines architecture, data structures, workflows, implementation milestones, and verification requirements.

This document specifies intended behavior. It does not claim that any feature, adapter, integration, or performance target has already been implemented or verified.

> **Gravity, defined across the estate (2026-11-10).** Two fields blended on every surface: each work
> carries an **instance field** (the folded taste of the declared influence sources, §0.4.6) and each
> reader a **reader field** (their own profile, decaying). Rank `(1 − g(u)) · local + g(u) · instance`,
> with `g(u)` rising as a function of the reader's own signals up to a ceiling below 1.0. The §16.5
> dial is the reader's brake on that, not the pull itself; `theme_dial_floor` is a floor under it.
> Never disclosed; aggregate only; no anonymous route may rank the catalogue by it. Definition:
> `10-Projects/gravity-model.md`.

**Amendments:** The taste-gravitational system (multi-dimensional taste profile, taste-weighted signals, resonance score, vanguard role, instance presets, and related extensions) is specified in `docs/spec-amendments/taste-gravitational-system.md`, which amends §0.4, §0.4.6, §9.7, §9.8, §9.9, §14.5, §16.2, §16.17–16.19, §17.6, §19, and §20.3. Where this document and the amendment conflict, the amendment governs. Implementation plan: `docs/plans/taste-gravitational-system-v2.md` (supersedes v1).

**Amendment — crawling posture, retention governance, and preservation (2026-09-27):** `docs/spec-amendments/crawling-retention-and-preservation.md` amends §7.6, §11.5, §11.11, §11.12, §11.15, §9.7.1, §9.7.2, §9.7.5, §9.7.6, §19.1, §25.2, §28.2 and §38, and adds §7.7, §11.10b, §11.12a, §11.15a, §11.15b and §19.15. In summary: `imports.honour_robots` becomes the three-valued `imports.robots_posture` (`strict | metadata_only | permissive`) with every fetch declaring a class; §11.15's `cache | aggregate` retention is built as specified with a per-reader body-request door; preservation targets earn credits and a badge for **verified live** preservation with a clawback when a destination dies; an operator may narrow who reads a cached body via `body_audience` (with a reader outside it learning nothing at all, byte-identical to a non-existent work); and a retention setting may be decided by a trust-gated community vote in `advisory` (default) or opt-in `binding` mode. Where it and this document conflict, the amendment governs. Implementation plan: `docs/plans/crawling-retention-preservation.md` (milestone M59).

# Spec amendment: advanced search, Phase 2 — the query planner

**Amendment — advanced search, Phase 2 (2026-10-01):** This amendment adds
**§15.4.1** (scoped sub-predicates, matching modes, expansion, typed values,
complexity budget, pretty-printer and diagnostics) and adds **§15.4.1.7**'s
deferral record. It amends **§15.3** and **§15.4**.

In summary: the query language gains parenthesised **scoped sub-predicates**
(`ship:(with:"A" with:"B" type:romantic)`) whose fields bind to one row of one
relation, because §15.3's rule that one character must never satisfy another
character's attributes is otherwise unreachable from the text surface — the
uncorrelated two-term form matches works where the pairing and the type come from
*different* relationship rows, which is measured, not hypothesised. It gains
`min_match(n, …)` for quantified conjunctions, `+children`/`^n` **taxonomy
expansion** over the materialised closure (migrations 0104/0105), typed
`ValueKind`s with `low..high` ranges and explicit comparison operators, a
**complexity budget** (AST depth, term count, expansion size, `min_match` arity)
that refuses a query by name rather than truncating it, one canonical
`ast -> text` **pretty-printer** with a `parse(print(ast)) == ast` property,
**span-based diagnostics**, and `query_version` on saved views with AST-transform
migration.

Two items from the source proposal are **refused as duplicates**: its `Ref(...)`
term becomes §15.4's existing query-alias mechanism rather than a second one, and
general regex is dropped in favour of §15.5's wildcards and `pg_trgm` suggestions.
One item is **deferred rather than refused**: embeddings and inferred tags. §47.10
and §49.9 refuse them *until §47.3's evaluation harness has data* — in those words,
not permanently — so semantic search is deferred, and
`work_index_policy.allow_embedding` defaults to `0` so the deferral is a database
default rather than an intention. Where this amendment and the main document
conflict, this amendment governs. Rationale and the full decision record: ADR 0026
(`docs/adr/0026-search-stays-on-sql.md`). Implementation plan:
`docs/plans/advanced-search-as-built.md` (Phase 2), milestone M46-05.

**ADR 0024 (2026-09-24):** This repository is the base for the consolidated from-scratch specification. The FicNexus gap analysis (`docs/spec-gaps-ficnexus.md`) is resolved by adoption: §16.1a adds the recommendation strategy registry (RRF blend, golden legacy-parity test, `rec.mode`), §11.16 adds the adapter porting backlog (port source: `fanfic-scrapers`, fixture-gated), §23.2 names the bot port source (`fanfic-archivist-bot`). Remaining work to that target state is planned in `docs/plans/remaining-work.md`.

---

# 0. Site Premise

## 0.1 In one sentence

Darkhold is a self-hosted, self-governing fanfiction platform that lets users shape their own experience through extensions, grows the body of available fiction through frictionless importing and writing, keeps authors motivated through a positivity-first feedback culture, and uses trust-level and quorum-based community governance so the administrator can focus on curating taste rather than policing behavior.

## 0.2 Priority stack

When two goals conflict, the higher-numbered priority yields to the lower-numbered one.

1. **Fully customizable website** through installable themes, recommendation engines, feed composition, widgets, writing tools, challenge variants, and reader enhancements — for the operator through §38 and the marketplace (§21), and for every user through their own layered settings (§46).
2. **Maximize available high-quality fiction** through aggressive importing, low-friction writing, effective discovery, and reader-behavior quality signals.
3. **Maximize positive feedback and suppress destructive negativity.** Only positive or constructive criticism reaches authors. Constructive critique requires opt-in.
4. **Grow admin-aligned fiction without becoming monothematic.** Private taste influence guided by deliberate diversity mechanisms.
5. **Trust-level self-governance with minimal administrator involvement.** Community moderates itself under stated policy.
6. **Quorum-based moderation and curation.** Significant decisions require multiple reviewers.
7. **Translate everything.** Interface fully translated; content translation available on demand.
8. **Revenue** through credits, subscriptions, and marketplace fees for resource-intensive operations.

## 0.3 Foundational protections

These are not priorities that yield to others. They constrain every priority above.

- Private libraries, drafts, reading history, source credentials, and pseud linkage stay private.
- Authors control their work. Readers control their data.
- Core reading, writing, publishing, and basic community participation remain free.
- Bounded resource use at every trust and payment level.
- Accessibility, child safety, and harassment protection are foundational.
- No purchased trust, purchased ranking, or purchased moderation authority.
- Credits and gamification rewards must never purchase trust, moderation authority, or search ranking.
- No advertising, no third-party trackers, no sponsored placement anywhere in the product.
- Third-party AI crawlers are refused by default (§24.14); a work's availability for AI training is the author's statement, not something the instance can enforce, and it is presented as such.
- The administrator's taste profile must never be visible, inferable, or hinted at through any user-facing label, multiplier name, or credit breakdown.
- **A metadata signal is a fact about a work, never a fact about a reader.** Whatever the exchange endpoint may accept (§11.17), reading history, progress, ratings, notes, private library membership, pseud linkage, drafts, source credentials and session identifiers are not among them, and this is enforced by the request schema rather than by trust in the sender. A sender that sends one is refused with a named error, not silently truncated.
- Honest verification claims. Feature presence in this document is not evidence of implementation.

---

# 0.4 Instance Topics

An instance **may** declare the topics it is about — but is never required to.
An instance whose focus is a kink or sensitive subject does not have to say so.

Each topic has three properties:
- **`name`** — the operator's own label ("hurt/comfort", "omegaverse", …).
- **`public`** — `true` means the topic is shown publicly (landing page, meta API, leaderboard descriptions); `false` means it is used only internally for recommendations and credit bonuses, never named.
- **`bonus_credits`** — extra credits a reader earns for finishing a work in that topic (default 0).

An instance may declare **multiple topics**; a work may match several; the
bonus stacks per matching public topic. Private topics earn the same bonus
but are never surfaced. **No topics = topic-agnostic**; the baseline gamification rules in §9.7 apply universally, no bonuses.

## 0.4.1 Gamification effects of public topics

An extra completion-credit row in §9.7.3: "Finish a work in a public topic" — `bonus_credits` per matching public topic, once per work per pseud, with the same minimum time-on-page gate as §9.7.3.

Per-public-topic leaderboard category in §9.7.5 (metric: works finished in that topic). Only appears when the operator declares at least one public topic.

## 0.4.2 Anti-gaming

The topic completion bonus never applies to a work the reader imported or wrote themselves. Same minimum time-on-page, same pseud isolation, same unique-source dedup as §9.7.8. A reader cannot inflate a topic bonus by re-reading the same work.

## 0.4.3 Reporting and visibility

`/api/v1/meta` surfaces the instance's public topic names only — never counts,
never flags indicating which are kink-related. Private topics are entirely invisible on every public surface.

Instance operators who do not declare any topics behave identically to a
topic-agnostic instance. Kink-focused instances are the **default**; declaring
anything is the deliberate act.

## 0.4.4 Configuration

```toml
# darkhold.toml
[site]
name = "Darkhold"
topics = [
  { name = "hurt/comfort", public = true,  bonus_credits = 3 },
  { name = "omegaverse",   public = false, bonus_credits = 5 },
]
```

Each entry: `name: String`, `public: bool`, `bonus_credits: i64` (default 0).

## 0.4.5 Monetization disclosure

`/api/v1/meta` also surfaces the instance's monetization state — pool
sizes, cap, median, fee range, weights — exactly as §20.10.7 specifies.
The disclosure is the anti-corruption mechanism: public, always visible,
and never optional when billing is enabled.

## 0.4.6 Theme mode semantics

An instance's **theme mode** decides how strongly topic gravity steers discovery:

| Mode | Effect on discovery |
|------|-------------------|
| `generic` | No instance-wide topic gravity. Each reader's personal taste and §16's dials apply normally. Public topics still earn §0.4.1 gamification bonuses, but do not rank a work higher for anyone who has not opted into them. |
| `thematic` | (Default.) The instance's declared public topics provide a bounded upward nudge in §43.2's candidate blend. A reader's §16.5 dial attenuates this nudge; when the dial reaches zero the nudge is neutralised entirely unless the operator has locked the dial (§0.4.6). |
| `adaptive` | The instance's theme drifts toward what its long-term contributors actually read and write, bounded by `adaptive_max_drift_bp`. The operator's declared topics are the starting anchor; the nudge may never exceed the anchor's strength plus the drift bound. |

The mode is configured under `[theme]`. The default is `thematic` — an instance that declares topics is assumed to want them to matter.

**Dial lock.** When `allow_user_opt_out = false`, the §16.5 dial's lower bound becomes `theme_dial_floor` (default 10%) rather than zero. The reader may attenuate but never neutralise topic gravity. This is the operator's curation prerogative; the landing page states the instance's dial policy when it is locked.

**Influence sources.** The `influence_sources` list orders who shapes instance taste, from strongest to weakest signal:

| Kind | What it contributes |
|------|-------------------|
| `operator_topics` | The declared public topics' tag vectors (§0.4). |
| `admin_taste` | The §16.2 administrator taste profile. |
| `long_term_users` | A composite of accounts whose tenure ≥ `long_term_tenure_days` (default 90) and contribution count ≥ `long_term_min_contributions` (default 5). Uses §16.16.1 contribution events — not logins. The §16.15 cohort floor (≥ 5 distinct accounts) applies, so a small in-group cannot masquerade as the readership. |

Adaptive mode requires `long_term_users` in `influence_sources`; startup validation refuses a configuration that drifts without a drift source. Each source is independent — an operator may run thematic mode with only `operator_topics`, or add `admin_taste` for a sharper profile.

**What the pull is, estate-wide (2026-11-10).** The instance field is the fold of `influence_sources`;
the reader field is that reader's own profile (§16.2/§16.16). The §16.5 dial is the reader's **brake** —
it narrows what the operator set and can never widen it — and `theme_dial_floor` is a floor under the
pull, not a ceiling on it. The estate's model adds the missing half: every surface also ranks by the
reader's **own field** as a positive term, and `g` **grows with the reader's accumulated signals** from
a low floor on a first visit to a ceiling below 1.0, so relevance-to-themselves comes first and the
instance's theme leads more the longer they stay. Reading only the dial as "gravity" is what makes the
pull static. Definition, invariants and the estate's mapping: `10-Projects/gravity-model.md`.

**Transparency.** `/api/v1/meta` surfaces the mode and influence sources (by kind only, not member identities). Adaptive mode additionally publishes a coarse histogram of topic-pull distribution: decile buckets of works by their topic-gravity score. This is enough to audit drift without enabling per-work gaming.

## 0.4.7 Instance accessibility mode

An instance declares who may reach it without identifying themselves. This is
one axis; a work's own `visibility` (§8) is the other, and the effective access
to any particular work is the two combined by the one eligibility service
(`can_access_content`, spec §7) rather than decided twice in two places.

### The three modes

| Mode | Anonymous browsing | Anonymous reading | Who is admitted |
|------|--------------------|-------------------|-----------------|
| `public` (default) | Allowed | Allowed up to the configured rating ceiling | Everyone |
| `walled_garden` | Refused with `401` | Refused | Everyone with an account |
| `private` | Refused with `401` | Refused | The operator only |

`public` is the default because §7 requires anonymous reading of suitable
public fiction to stay available; an instance that closed that door by default
would be a different product from the one specified here.

### Configuration

```toml
[instance]
mode = "walled_garden"   # public | walled_garden | private
```

An unrecognised value stops startup. This is deliberate: a misspelling that
silently fell back to `public` would open an instance its operator believed
closed, and the person who could detect it — a stranger — is the last to be
told.

### What stays open in a closed instance

Two surfaces remain reachable without a session in every mode except `private`:
the landing page and `GET /api/v1/meta`. A reader who cannot see that sign-in
exists cannot sign in, and a client that cannot read the instance's policy
cannot know what it will be refused. `meta` therefore reports the mode
explicitly (`policy.instance_mode`) alongside its effect
(`policy.anonymous_reading`), so a client never has to infer one from the other.

### Relationship to work visibility

The instance mode sets the floor; the work's own visibility can only be
narrower, never wider. A `restricted` work behind a `private` instance is still
closed to every non-operator; a `public` work on a `walled_garden` instance is
still closed to anonymous readers. `private` is an operator posture for
maintenance and isolated development, not a per-work setting, and it is
deliberately the same word the work axis already uses for a different thing —
which is why the two are named `instance.mode` and `works.visibility` and never
both called "private" in configuration.

### Enforcement

No middleware makes this decision on its own. The mode is translated once into
an `AccessPolicy` (`InstanceMode::access_policy`), whose
`anonymous_reading_enabled` flag is the field the eligibility service already
reads. Every surface that shows content therefore honours the instance mode by
construction, and a new surface cannot forget: it gets the default policy from
one place, and the mode from the same one.

`private` additionally requires a trust level of TL>5 on every request. That
rule is a governance rule, not a content rule, and it is enforced where
operator authorization already is rather than duplicated in the content path.

---

# 1. Ground Rules for Implementation

## 1.1 Completion means working behavior

A feature is complete only when:

- Its database migrations exist.
- Its backend behavior exists.
- Its permissions are enforced server-side.
- Its frontend uses the real backend.
- Its loading, empty, error, and success states exist.
- Relevant automated tests pass.
- Its documentation matches the implementation.

A screen containing mock data is not an implemented feature.

## 1.2 Track verification honestly

Maintain `docs/verification.md` with these statuses:

- Implemented and locally tested.
- Implemented and fixture tested.
- Implemented but not executed.
- External integration not live verified.
- Partially implemented.
- Unsupported.

Importer, extension, translation-provider, and payment-provider support use the same distinction. Never count a skeleton as a supported integration. Never promise adapter counts in advance.

## 1.3 Build vertical slices

Complete small end-to-end workflows before expanding them.

Priority slices:

> Install extension → configure → use → uninstall.

> Paste URL → private import → read → download → offline read.

> Publish chapter → reader appreciates → author sees positive feedback.

> Report negative comment → quorum review → hide or approve.

> Request translation → pay credits → review → publish.

Do not build fifty backend endpoints before connecting the first frontend page.

## 1.4 Architectural decision records

Store decisions in `docs/adr/`:

```text
0001-stack.md
0002-content-model.md
0003-pseud-isolation.md
0004-extension-marketplace-architecture.md
0005-import-storage-and-deduplication.md
0006-source-credentials.md
0007-cross-source-identity.md
0008-positivity-filter-model.md
0009-quorum-and-trust-thresholds.md
0010-translation-pipeline.md
0011-credit-and-billing-model.md
0012-analytics-and-retention.md
0013-gamification-and-quality-metrics.md
0014-declarative-recipes-vs-scripting.md
0015-shadowban-policy.md
0016-presence-and-typing-indicators.md
0017-work-monetization.md
0018-ai-crawler-posture.md
0019-media-entity-model.md
0020-redistribution-floor.md
0021-browse-ordering-contract.md
0022-demand-weight.md
```

## 1.5 Features do not override foundational protections

No feature—including a paid or admin-configured one—may:

- Reveal hidden pseud linkage.
- Bypass content eligibility checks.
- Purchase trust, ranking, or moderation authority.
- Reward output volume, or compound it into a ladder. Leaderboards, badges, bounties, and credits are permitted; their metrics must measure quality and the instance's declared themes (§0.4) — completion, positive feedback, contribution to the body of available fiction — never word count, post count, works published, or time online. Recognition is episodic (a leaderboard period, an achievement) or spendable (a credit), never a lifetime personal total (§9.7.1).
- Disable meaningful recommendation opt-out.
- Remove the free core.
- Publish machine translations as human work.
- Expose private libraries or reading history.

## 1.6 Requirements traceability

Maintain `docs/requirements.csv` with:

```text
requirement_id
description
priority (1-8, foundational)
milestone
backend_owner
frontend_surface
privacy_class
acceptance_test
verification_status
documentation_path
```

Every optional integration also has disabled, unavailable, misconfigured, and failed states.

---

# 2. Selected Architecture

## 2.1 Stack

| Area | Choice |
|---|---|
| Backend | Rust |
| HTTP | Axum |
| Async execution | Tokio |
| Serialization | Serde |
| Database access | SQLx |
| Frontend | Svelte + TypeScript + Vite |
| Editor | Tiptap with a restricted document schema |
| Styling | CSS variables, scoped component CSS, design tokens |
| SQLite search | FTS5 with trigram extensions for fuzzy matching |
| PostgreSQL search | Native full-text search with `pg_trgm` for fuzzy matching |
| Browser testing | Playwright |
| Frontend unit tests | Vitest |
| WASM execution | `wasmi` initially |
| Reverse proxy | Caddy |
| Service management | systemd |
| Default storage | Local filesystem |
| Optional billing | Payment processor adapter (operator-chosen), with billing-disabled operation |
| Optional AI (translation, summarization, classification) | Provider interface with pluggable adapters including Ollama |
| Optional caching | Redis, with in-process fallback |

Pin compatible versions and commit lockfiles.

### Why Rust

Native compilation, memory efficiency, an expressive type system, and ARM64 support.

### Why Svelte and TypeScript

Concise interactive frontend code that works well with browser APIs and does not require Node.js in production.

### Why a modular monolith

Simplified local development, transactions, deployment, backups, debugging, and resource control. A separate worker process is an optional operating mode of the same executable.

### Why a single instance per deployment

Multi-tenancy is explicitly excluded. Data isolation, pseud privacy, and resource accounting are enormously simpler in a single-tenant design. Operators who need multiple communities run multiple instances.

## 2.2 Runtime components

```text
Browser / Installed PWA / Authorized API Client / Bot
                       |
                     HTTPS
                       |
                     Caddy
                       |
              Darkhold executable
                ├── HTTP/API
                ├── Embedded frontend
                ├── Public page rendering
                ├── Extension host (WASM)
                ├── Job scheduler
                ├── Import workers
                ├── Export workers
                ├── Translation workers
                ├── Search indexing
                ├── Positivity filter service
                ├── Notification delivery
                └── Federation workers
                       |
               SQLite or PostgreSQL
                       |
               Local file storage
```

Optional integrations:

- SMTP.
- Browser push infrastructure.
- Payment processor.
- Document converters.
- AI providers for translation, summarization, and comment classification.
- ActivityPub servers.
- Chat platforms.
- Redis.

Core reading, writing, publishing, private importing, and basic community must remain functional without optional cloud services.

**Payment processor compatibility.** The operator chooses the payment
processor adapter and owns its compatibility with the content the instance
hosts: mainstream processors restrict adult content in their terms of
service and freeze accounts that host it. The spec names no processor; the
operator must select one whose content policy matches the instance's
(§20.9). This is an operator compliance concern, not a platform feature.

## 2.3 Repository structure

### 2.3.1 `darkhold_metadata` — the shared exchange contract

`crates/metadata` is a dependency-light crate — serde, no database types, no
IO, no HTTP client — defining the wire types both sides compile against:
`WorkSignal`, `CanonicalWork`, `EntityRef`, `SignalBatch`, `CanonicalBatch` and
`ExchangeVersion`.

It is separate from the server crates on purpose. Nothing in `darkhold-app` or
`darkhold-db` depends on it, so it can be written and published at any point in
the build order without waiting for the rest of the architecture, and a compatible
third-party implementation never has to adopt Darkhold's database. Version
incompatibility is negotiated through `ExchangeVersion`; a client that cannot
agree a version is refused with the range the server supports rather than being
allowed to guess.

```text
darkhold/
├── Cargo.toml
├── Cargo.lock
├── crates/
│   ├── app/
│   ├── domain/
│   ├── db/
│   ├── identity/
│   ├── content/
│   ├── imports/
│   ├── library/
│   ├── search/
│   ├── discovery/
│   ├── community/
│   ├── positivity/
│   ├── governance/
│   ├── economy/
│   ├── extensions/
│   ├── translation/
│   └── integrations/
├── frontend/
│   ├── src/
│   │   ├── app/
│   │   ├── components/
│   │   ├── features/
│   │   ├── routes/
│   │   ├── stores/
│   │   ├── styles/
│   │   └── locales/
│   └── tests/
├── migrations/
│   ├── sqlite/
│   └── postgres/
├── fixtures/
├── scripts/
├── packaging/
│   ├── systemd/
│   ├── caddy/
│   └── docker/
└── docs/
```

## 2.4 Distribution

Use AGPL-3.0-or-later for first-party application code with compatible dependency licensing and documented notices. Include license notices, source-code link in the application, operator guidance for modified deployments, and a dependency inventory.

Imported fiction remains subject to its own rights and permissions.

Provide official distribution artifacts:

- Single-binary builds for x86-64 and ARM64.
- Dockerfile and docker-compose reference configuration.
- systemd unit files.
- Caddyfile examples.

---

# 3. Shared Engineering Conventions

## 3.1 IDs and timestamps

Use UUIDs for primary identifiers. Store as native UUID (PostgreSQL) or consistently encoded UUID (SQLite). Public API uses UUID strings. Timestamps are UTC internally, RFC 3339 in APIs. Display in the user's locale.

Do not expose sequential IDs or ownership through public URLs.

## 3.2 Money, credits, and counts

- Money: integer minor currency units.
- Credits: integer units.
- Word counts: nonnegative integers.
- Never use floating-point for balances.

Statistical estimates, recommendation scores, and positivity classifications may use floating-point with documented interpretation.

## 3.3 API conventions

Prefix application endpoints with `/api/v1`.

Successful collections:

```json
{
  "items": [],
  "next_cursor": null
}
```

Errors:

```json
{
  "error": {
    "code": "REVISION_CONFLICT",
    "message": "This chapter changed since you opened it.",
    "field_errors": {},
    "request_id": "..."
  }
}
```

Important error codes:

```text
AUTH_REQUIRED
ACCESS_DENIED
NOT_FOUND
VALIDATION_FAILED
REVISION_CONFLICT
RATE_LIMITED
QUOTA_EXCEEDED
CONTENT_RESTRICTED
SOURCE_UNSUPPORTED
SOURCE_UNAVAILABLE
SOURCE_AUTH_REQUIRED
SOURCE_CREDENTIAL_EXPIRED
IMPORT_REVIEW_REQUIRED
QUERY_INVALID
QUERY_TOO_COMPLEX
JOB_FAILED
CONVERTER_UNAVAILABLE
INSUFFICIENT_CREDITS
EXTENSION_PERMISSION_DENIED
EXTENSION_QUOTA_EXCEEDED
COMMENT_HELD_FOR_REVIEW
TRANSLATION_UNAVAILABLE
TRANSLATION_PERMISSION_REQUIRED
QUORUM_INSUFFICIENT
DMCA_TAKEDOWN_PENDING
```

Use `404` rather than revealing inaccessible private objects.

Translate user-facing messages without changing machine codes.

## 3.4 Concurrency

Every editable resource has a monotonically increasing `version`. Updates include `expected_version`. Version mismatch returns `409 REVISION_CONFLICT`.

## 3.5 Authentication

Use opaque server-managed sessions in secure cookies (`HttpOnly`, `Secure` in production, appropriate `SameSite`, narrow path/domain, explicit expiry and revocation). CSRF protection for state-changing cookie-authenticated requests. API integrations use separately issued, scoped tokens with hashed storage.

## 3.6 Authorization

```text
authenticate or establish anonymous actor
→ resolve active pseud where applicable
→ load resource
→ evaluate policy
→ perform operation
→ record required audit event
```

Policy lives in policy functions, not scattered frontend checks. Frontend visibility is convenience, not security.

## 3.7 Privacy classifications

Classify data and endpoints as:

- Public.
- Unlisted.
- Restricted community.
- Pseud-private.
- Account-security.
- Source-secret.
- Staff-confidential.
- Aggregate-public.
- Aggregate-internal.

Cache keys, search indexes, analytics, notifications, and background jobs preserve these classifications.

## 3.8 Rate limiting

Layered limits: account or API token, anonymous first-party client identifier, IP/network ceiling, endpoint/resource class, source domain, concurrent job count, expensive-operation budget. An anonymous client identifier is untrusted and does not bypass network ceilings. Trust forwarded IP headers only from configured proxies.

---

# 4. Database Plan

Use database-specific migrations and repository implementations where SQL differs. Run integration tests against SQLite and PostgreSQL from the beginning.

## 4.1 Shared table conventions

Unless inappropriate, mutable tables contain `id`, `created_at`, `updated_at`, `version`. Index foreign keys used in lookups, owner+time pairs, status+next-processing time for jobs, unique normalized handles, canonical source identifiers, composite filter keys, and search document scope+revision.

Use JSON for flexible documents and extension manifests, not as a substitute for searchable relationship data. Document deletion and retention behavior per migration.

## 4.2 Identity tables

| Table | Important fields |
|---|---|
| `accounts` | status, email, email_verified_at, age_state, registration_mode_at_signup |
| `password_credentials` | account_id, password_hash |
| `sessions` | token_hash, account_id, expires_at, revoked_at |
| `recovery_tokens` | token_hash, purpose, expires_at, used_at |
| `second_factors` | account_id, type, encrypted_secret |
| `pseuds` | account_id, handle, display_name, bio, discoverability |
| `public_pseud_links` | source_pseud_id, target_pseud_id |
| `privacy_settings` | account_id/pseud_id, individual policy fields |
| `age_assessments` | account_id, age_band, assurance_method, policy_version |
| `guardian_authorizations` | account_id, status, verification_reference, expiry |
| `blocks` | source_pseud_id, target_pseud_id |
| `mutes` | pseud_id, target_type, target_id, mute_scope |
| `api_tokens` | account_id, acting_pseud_id, token_hash, scopes, expiry |
| `integration_authorizations` | account_id, client_id, granted_scopes, expiry, revoked_at |
| `invitations` | issuer_account_id, code_hash, expiry, used_at, used_by_account_id |
| `registration_applications` | applicant_reference, status, submitted_at, reviewer_account_id, decision_at |

Only specifically authorized staff may retrieve private pseud ownership.

Mute scopes include: hide from feed, hide from search results, hide comments authored by, and combinations.

## 4.3 Content and identity tables

| Table | Important fields |
|---|---|
| `works` | title, summary, language, rating, visibility, lifecycle, completion |
| `work_contributors` | work_id, pseud_id, role, public_attribution |
| `chapters` | work_id, order_key, title, current_revision_id |
| `chapter_revisions` | chapter_id, document_json, sanitized_html, plain_text, word_count |
| `publication_events` | work_id, chapter_id, action, published_at |
| `series` | title, description, owner_pseud_id |
| `series_entries` | series_id, work_id, position |
| `work_relations` | source_work_id, target_work_id, relation_type |
| `media_assets` | owner_id, storage_key, media_type, size, checksum |
| `collaboration_invites` | work_id, invited_pseud_id, role, status |
| `story_identities` | canonical metadata, visibility, status |
| `story_identity_members` | identity_id, work_id/external_record_id, edition_relation |
| `identity_merge_proposals` | proposed members, evidence, status |
| `identity_merge_history` | previous identities, resulting identity, decision_reference |
| `work_feedback_preferences` | work_id, accepts_critique, accepts_anonymous_thanks, custom_note |
| `dmca_notices` | claimant_reference, targeted_content, status, filed_at, resolved_at |
| `dmca_counter_notices` | notice_id, submitter_account_id, status, filed_at |

## 4.4 Import and storage tables

| Table | Important fields |
|---|---|
| `sources` | domain, adapter_id, enabled, rate_policy |
| `adapter_versions` | adapter_id, version, verification_status |
| `source_health_windows` | source_id, adapter_version, outcome_counts, latency_summary |
| `source_incidents` | source_id, status, failure_class, opened_at, resolved_at |
| `external_records` | source_id, normalized_source_key, public metadata |
| `library_items` | owner_pseud_id, origin_type, work_id/external_record_id |
| `import_snapshots` | library_item_id, source_revision, metadata, checksum |
| `import_chapters` | snapshot_id, source_chapter_key, order, content_reference |
| `import_jobs` | owner_pseud_id, source_url, destination, status |
| `import_attempts` | job_id, stage, result, redacted_error |
| `provenance_records` | item_id, source_url, author_label, import_time, permission_state |
| `source_credentials` | owner_pseud_id, source_id, secret_type, ciphertext, nonce, key_id, expires_at |
| `source_credential_consents` | credential_id, policy_version, accepted_at, revoked_at |
| `import_batches` | owner_pseud_id, kind, source_reference, destination, status |
| `import_batch_entries` | batch_id, source_key, job_id, outcome |
| `preservation_batches` | manifest_reference, permission_basis, collection_id, review_state |
| `content_blobs` | storage_key, checksum, size, media_type, retention_class |
| `content_references` | blob_id, authorized_resource_type, authorized_resource_id |
| `source_revision_cache_entries` | source_key, revision_key, security_scope, blob_id, expiry |
| `author_watches` | owner_pseud_id, source_key, last_seen_bibliography_revision |
| `cross_post_targets` | work_id, destination_source_id, external_reference, status |

## 4.5 Taxonomy tables

```text
canonical_entities
entity_aliases
entity_relations
work_characters
work_character_attributes
work_character_roles
relationships
relationship_participants
work_relationships
work_relationship_dynamics
work_tags
tag_proposals
tag_votes
tag_merge_history
metadata_completeness
metadata_correction_proposals
metadata_suggestions
mood_tags
work_moods
rating_check_flags
```

Alias uniqueness is scoped by type and namespace. Relationship participant sets have a stable canonical signature. Character attributes belong to an identified work-character assertion. Relationship prominence belongs to the work's assertion. Spoiler status belongs to the assertion. Merges preserve redirects and history. Suggestions do not become author assertions without appropriate approval.

## 4.6 Other entity groups

| Module | Tables |
|---|---|
| Library | bookmarks, notes, shelves, shelf_entries, reading_progress, reading_events, reading_aggregates, saved_searches, search_alerts, author_watches, reading_goals |
| Reader feedback | ratings, reviews, review_revisions, work_metric_aggregates, quick_reactions, appreciation_notes, cheer_events |
| Positivity | comment_classifications, feedback_holds, moderation_queue_entries, author_visible_feedback, classifier_training_signals |
| Jobs | jobs, job_attempts, job_events, outbox_events |
| Search | search_documents, search_index_state, search_demand_aggregates, fuzzy_correction_suggestions |
| Community | comments, reactions, follows, subscriptions, groups, memberships, boards, topics, posts, polls, poll_votes, post_drafts, scheduled_posts |
| Forum depth | topic_read_states, topic_tags, topic_tag_assignments, watch_preferences, mention_events |
| Messaging | conversations, conversation_members, messages, chat_rooms, presence_preferences |
| Collections | collections, collection_roles, collection_submissions, collection_entries |
| Writing events | challenges, prompts, signups, assignments, claims, fulfillments, mentorships, sprints, wishlist_items, wishlist_votes, request_candidates |
| Governance | trust_policies, trust_history, expertise, role_assignments, reports, cases, proposals, votes, sanctions, appeals, audit_events, process_feedback, quorum_records, shadowban_actions |
| Economy | wallets, ledger_transactions, ledger_entries, credit_holds, subscriptions, payment_events, bounties, entitlements, work_pricing, work_entitlements, author_earnings_ledger, payouts, monetization_assertions, pool_b_distributions, monetization_period_summaries, work_ai_declarations |
| Extensions | packages, package_versions, manifests, installations, grants, reviews, approvals, execution_usage, revocations, extension_purchases, extension_ratings, webhook_subscriptions |
| Discovery | user_preferences, taste_profiles, taste_profile_versions, permitted_signals, exposure_events, aggregate_affinities, similarity_suggestions, similarity_votes, recommendation_recipes, recipe_versions, diversity_budgets, editorial_picks, browse_sort_preferences, taste_sources, taste_source_members, demand_weights, demand_weight_history, demand_signal_events, demand_diversity_state |
| Interface | dashboard_layouts, widget_instances, user_locale_preferences, navigation_customizations |
| Integrations | notifications, notification_preferences, push_subscriptions, feed_tokens, federation_actors, federation_deliveries, delivery_addresses, bot_links, sitemap_state |
| Translation | translation_requests, translation_jobs, translation_reviews, translated_works, translation_permissions, translation_memory_entries |
| Operations | aggregate_site_metrics, security_events, retention_runs, feature_flags, ab_test_assignments |

Introduce each schema through its owning vertical slice.

---

# 5. Milestone 0: Repository, Tooling, and Running Application

## Implement

1. Rust workspace and frontend.
2. Development configuration.
3. Structured logging with request IDs.
4. Embedded frontend assets.
5. Database selection.
6. Migration commands.
7. Health endpoints.
8. Development seed command.
9. Continuous integration.
10. Dependency and license checks.
11. OpenAPI generation infrastructure.
12. Docker packaging.
13. Feature flag infrastructure.

Commands:

```text
darkhold serve
darkhold worker
darkhold migrate
darkhold seed --development
darkhold doctor
darkhold flags list
darkhold flags set <name> <value>
```

Configuration precedence: command-line → environment variable → configuration file → documented default.

Never log secrets, full authenticated URLs, private feed tokens, or source credential material.

## Feature flags

Server-side feature flags support:

- Gradual rollout of new features.
- Kill switches for problematic features.
- Per-environment configuration.

Feature flags do not affect security, privacy, or safety features. Those are always on.

Flags are visible to administrators. Users are not routinely told which flags affect them. Flags never target individual users for behavior experiments without explicit consent.

## Acceptance

- Clean checkout builds.
- SQLite and PostgreSQL startup both work.
- Frontend page loads from the Rust executable.
- `/health/live` and `/health/ready` work.
- Production startup rejects unsafe development configuration.
- OpenAPI reflects implemented endpoints only.
- Docker image builds and runs both databases.
- Feature flags can be toggled without restart.

---

# 6. Milestone 1: Design System, Navigation, Localisation, and Extension Slots

Priority 1 (customization) and priority 7 (translation) start here.

## 6.1 Reusable components

Buttons, links, inputs, labels, selects, comboboxes, dialogs, drawers, tabs, pagination, toasts, error summaries, loading skeletons, work cards, metadata chips, identity switcher, empty-state panels, job-progress panel, source-health badge, visibility selector, permission-request panel, positivity-context banner, feedback-preferences panel, extension-slot boundaries.

Design tokens:

```text
color.background
color.surface
color.text
color.muted
color.primary
color.danger
color.positive
space.*
radius.*
font.interface
font.reader
```

Visual direction: warm neutral surfaces, deep plum accent, restrained teal secondary accent, generous spacing, light/dark/system modes.

## 6.2 Navigation

Desktop:

```text
Discover | Search | Library | Write | Community | Notifications | Pseud
```

Mobile:

```text
Discover | Search | Library | Write | More
```

Reader pages may use a reduced shell.

Users may customize navigation by pinning their most-used links. Safety controls, moderation notices, extension management, and the notifications entry cannot be hidden.

## 6.3 Extension slot architecture

Establish extension slots from Milestone 1 so the marketplace has stable integration points:

- Dashboard widget slots.
- Reader sidebar slots.
- Work-page metadata slots.
- Search-result decorator slots.
- Writing-tool panel slots.
- Theme override tokens.

Slots have documented data contracts, size constraints, and permission requirements. The extension host does not exist yet (Milestone 15), but slot contracts do so first-party features use the same mechanism third-party extensions will.

## 6.4 Command palette

Provide `Ctrl+K` / `Cmd+K`.

Initial commands: search works, paste URL to import, open library, resume reading, create draft, switch pseud, open saved view, install extension, open help, change appearance, change language.

Mutating commands require ordinary confirmation. Do not intercept editor or assistive-technology shortcuts.

## 6.5 Interface localisation

Localise interface chrome, not just work metadata.

Requirements:

- Message catalogs from the beginning.
- Locale-aware pluralization.
- Date, number, and currency formatting.
- No sentence construction by concatenating fragments.
- Language selector independent of work-language preferences.
- Document `lang` and direction attributes.
- Support for longer translations and right-to-left text.
- Locale fallback without blank labels.

Initial catalogs: English and Spanish. Additional locales through the same contribution workflow. Do not advertise a locale as complete until reviewed.

## 6.6 Contextual help

Contextual `?` links, in-app help panel or modal, direct links to documentation, "try it" links that prefill forms, searchable help, non-JavaScript help where practical. Help and tutorial share topic identifiers. Never put credentials, private draft text, or sensitive queries into help deep-link URLs.

## 6.7 Appearance modes

Two first-party layout presets:

- **Modern:** card-oriented discovery and contemporary navigation.
- **Archive:** compact metadata, list-oriented browsing.

Themes and layout presets from the marketplace override these. Reader typography remains independently configurable. Neither preset may hide safety controls, attribution, or essential metadata.

Beyond the presets:

- **Accent colour choice** decoupled from full themes: one token, a small palette, trivial to ship, enormous felt customization.
- **Reader-only themes** distinct from interface themes. A reader who wants a dark reading surface on a light interface, or the reverse, gets both without one overriding the other.
- **Appearance import/export**: a full appearance bundle — theme, accent, reader settings, dashboard layout — as one JSON file. This is what makes customization portable between self-hosted instances.
- **Per-pseud appearance.** An account shares identity across its pseuds but not necessarily an environment; appearance follows the same per-pseud rule as dashboard layouts (§16.8).

## Acceptance

- Keyboard operation and visible focus.
- Dialog focus trapping and restoration.
- Usability at 320 CSS pixels and 200% zoom.
- Reduced-motion support.
- Accessible error announcements.
- Critical journeys work in English and Spanish.
- Pseudolocalisation catches clipping.
- Extension slots render placeholder content until Milestone 15.
- Navigation customization cannot hide safety controls.
- Help links validated in CI.

---

# 7. Milestone 2: Accounts, Pseuds, Privacy, Age Policy, and Registration Modes

## 7.1 Implement

- Registration, login, password reset, email verification.
- Session listing and revocation.
- Sign-in alerts: a new session on an account notifies the account's verified address, naming the device class and general region, and the alert is opt-out rather than opt-in.
- TOTP and recovery codes.
- Pseud creation and switching.
- Privacy settings.
- Block and mute primitives with scoped mutes.
- Age-policy state.
- Scoped API tokens.
- Per-pseud learning, reading-history, and feedback-visibility controls.
- Registration modes: open, invite-only, application-based.
- Invite code generation and tracking.
- Registration application queue.

Use an established password-hashing implementation with reviewed parameters.

## 7.2 Pseud behavior

Each pseud has separate: public profile, works, follows, messages, recommendation settings, ratings and reviews, feedback preferences, public bookmarks, reading history, dashboard layout, navigation customization, installed extensions, source credential grants, notification preferences, presence preferences, and language preferences.

The account shares: credentials, security state, private wallet, trust eligibility, and invite quota.

Do not publicly reveal shared ownership.

A scoped integration token binds to an explicitly selected pseud unless it genuinely needs account-level functions.

## 7.3 Age implementation

State machine:

```text
unknown → declared_minor → declared_adult
       → authorization_required → authorized_under_policy → restricted
```

Do not treat self-declared adult as verified. For a Spain-based operator, Spain generally uses 14 as the threshold for child data-processing consent; this does not settle all age-related obligations. Do not enable unrestricted child registration through a checkbox without a legally and operationally established workflow.

Avoid collecting full birth dates unless necessary.

## 7.4 Registration modes

Administrator selects the active mode:

- **Open:** any visitor may register.
- **Invite-only:** registration requires a valid invite code.
- **Application-based:** applicants submit a short application; moderators review.

Invite codes:

- Issued by users with sufficient trust (configurable).
- Have an expiry date.
- Have a use count limit (default one).
- Track who used the invite.
- Never reveal the inviter's pseuds to the invitee.
- Can be revoked before use.

Registration applications:

- Include a short "why do you want to join" field.
- Enter a moderator review queue (quorum required per policy).
- Applicants receive a decision notification.
- Rejected applications may be resubmitted after a cooldown.
- Applications do not expose applicant IP or fingerprint data to reviewers by default.

## 7.5 Blocks and scoped mutes

Blocks are bidirectional invisibility: neither party sees the other's content or can contact them.

Mutes are one-directional and scopable:

- Mute from feed only (still visible in search).
- Mute from search results (visible in feed if followed).
- Mute comments authored by (their comments hidden on your works and works you read).
- Mute entirely (equivalent to a soft block from the muter's side).
- Mute specific fandoms, tags, or moods.

Mutes are private to the muter. Muted parties are not notified.

## 7.6 Shared content eligibility

```text
can_access_content(actor, content_rating, visibility, policy)
```

Use for reader, search, downloads, feeds, notifications, recommendations, API, extensions, bots, translations, and public statistics.

## 7.7 API

```text
POST   /api/v1/auth/register
POST   /api/v1/auth/login
POST   /api/v1/auth/logout
POST   /api/v1/auth/password-reset
POST   /api/v1/auth/password-reset/complete
GET    /api/v1/auth/sessions
DELETE /api/v1/auth/sessions/:id

GET    /api/v1/pseuds
POST   /api/v1/pseuds
PATCH  /api/v1/pseuds/:id
POST   /api/v1/pseuds/:id/activate

GET    /api/v1/settings/privacy
PATCH  /api/v1/settings/privacy
GET    /api/v1/settings/content
PATCH  /api/v1/settings/content
GET    /api/v1/settings/feedback
PATCH  /api/v1/settings/feedback
GET    /api/v1/settings/presence
PATCH  /api/v1/settings/presence

GET    /api/v1/api-tokens
POST   /api/v1/api-tokens
DELETE /api/v1/api-tokens/:id

GET    /api/v1/invitations
POST   /api/v1/invitations
DELETE /api/v1/invitations/:id

POST   /api/v1/registration-applications
GET    /api/v1/registration-applications/:id (own only)
```

## 7.8 First-run experience

A new account's first session ends in something to read, not in an empty shelf.

The flow is short, skippable and resumable:

- **Choose fandoms.** A searchable selection with no minimum and no maximum.
- **Choose a few moods or tones** from the taxonomy (§15.8).
- **Choose a format preference:** written, media, or both (§30).
- **State the content notes the reader wants surfaced**, drawn from the content-note vocabulary (§15.16), so the first work shown already respects them.
- **Offer the taste calibration arena.** A complementary phase that solves a problem like/dislike can't: identifying which dimensions of taste matter most to this reader. Present 4 works sharing at least one major attribute (fandom, genre, or length bracket); the reader picks best and worst. The forced tradeoff reveals dimensional weights (prose vs pacing vs characterization) that absolute swipes conflate. Show a 300-word passage — prose is the hardest dimension to judge from summaries. After 20-40 rounds the system has a reliable weight vector via Plackett-Luce. Optional "why?" reason tags (prose/pacing/characters/premise/vibe) accelerate convergence. The arena runs on signup and monthly mini-rounds track drift; daily 3-point swipes (love/okay/skip) then provide absolute calibration against those weights. Full spec: `docs/spec-amendments/taste-gravitational-system.md` §0.4.2a. Skippable.
- The reader is then shown a small set of works drawn from what they just said, each with the reason it was chosen stated in plain language.
- **The same ballot also rates the works themselves** (`docs/spec-amendments/arena-work-ladder.md`, §12.4a). A 4-card best/worst ballot is five pairwise comparisons — best over both middles and the worst, each middle over the worst — and they feed a Glicko-2 works ladder, one rating period per work per ballot. The dimensional weights above are unchanged and remain the ballot's stated purpose; the works ladder is the catalogue-quality signal the same tap yields for free, stored in `work_ratings` for the discovery ranking to read. Where an instance's works carry no dimension-named tags, the dimensional update records nothing (a comparison the cards do not differ on is not evidence) rather than counting a loss.

Rules:

- **The first session ends with a work being opened.** If the stated preferences produce too few results, the flow says so and widens the recommendation honestly rather than presenting generic trending content as though it matched.
- Everything chosen here is editable afterwards in the ordinary settings, and the flow is re-runnable from help.
- **The flow explains the comment norms before the reader can post:** appreciation is the default, critique is opt-in per work (§8.4), and the filter (§12.1) is described as what it is. A reader who has not been told meets the norms as a surprise rather than as a culture.
- The flow never asks for a real name, never requires contact details beyond what registration required, and adds nothing to the reader's public profile.
- Skipping the flow leaves a working account, and recommendations then fall back to the baseline engines (§16.1) with the coverage caveat stated.
- Recommendation coverage is stated honestly throughout: a reader is told which signals are in use, and a first-session recommendation is labeled as based on stated preferences rather than on behavior.

## Acceptance

- No cross-account pseud editing.
- No hidden linkage in public responses.
- Revocation takes effect.
- Frontend bypass cannot retrieve restricted content.
- Sensitive data absent from logs.
- Minor-protective messaging defaults persisted.
- Private history, source credentials, and extension grants remain compartmentalized after pseud switching.
- Invite codes cannot be reused beyond their limit.
- Registration applications route to the moderator queue.
- Mute scopes take effect immediately across all surfaces.

---

# 8. Milestone 3: Drafts, Chapters, Publishing, Feedback Preferences, and Post Drafts

## 8.1 First vertical slice

Create draft → add chapter → save → preview → publish → read publicly → edit → republish.

## 8.2 Work states

```text
Lifecycle: draft | scheduled | published | withdrawn | deleted
Visibility: public | unlisted | restricted
Completion: in_progress | complete | hiatus | abandoned
```

Explain that unlisted content is accessible to anyone with the URL under applicable restrictions.

## 8.3 Editor

Restricted Tiptap schema: paragraphs, headings, emphasis, strong, lists, blockquotes, links, scene breaks, author notes, footnotes, endnotes.

- **Author notes** are first-class blocks, placed before or after a chapter's body and clearly distinguished from the story text. A note before the body carries posting context — schedule, warning pointers, thanks; a note after it carries replies and next-chapter plans. Both collapse in the reader once a reader has hidden them, and both are excluded from word counts, from exports' main body, and from body search (§15.9).
- **Footnotes and endnotes** are structured: a footnote anchor in the body resolves to a note rendered at the chapter's foot; an endnote collects to the work's end matter. They survive export (§13.1) as native EPUB footnotes where the format supports them and as clearly marked sections where it does not.

No arbitrary HTML, scripts, iframes, or embedded objects initially.

Autosave: debounce → local recovery save → versioned server update → visible saved/saving/offline/conflict state. Preserve local text when server rejects.

Imported DOCX, HTML, EPUB, and Markdown convert into the same restricted schema before becoming editable drafts.

## 8.4 Feedback preferences

Per work, per pseud, and per account default:

- Accept public comments (yes/no/moderated).
- Accept anonymous appreciation notes.
- Accept quick reactions.
- Accept private thank-you messages.
- Accept constructive critique (opt-in, default off).
- Custom author note shown to readers before commenting.

These preferences drive the positivity filter (Milestone 12).

## 8.5 Publishing transaction

In one transaction: validate metadata, verify contributor permissions, update publication state, record publication event, insert outbox events for notifications and indexing.

Do not send email inside the transaction. Scheduled publication uses the same idempotent service.

## 8.6 Post drafts and scheduled posts

Forum posts and comments support local draft saving:

- Automatic draft recovery on refresh.
- Optional server-side draft storage per pseud.
- Draft expiry after a configurable period.
- Draft encryption is not implied; drafts share pseud privacy classification.

Scheduled posts:

- Available for forum topics and forum posts.
- Positivity filter applies at publication time, not creation time.
- Author may edit or cancel before publication.
- Failed scheduled publications notify the author with reason.

## 8.7 API

```text
POST   /api/v1/works
GET    /api/v1/works/:id
PATCH  /api/v1/works/:id
POST   /api/v1/works/:id/publish
POST   /api/v1/works/:id/withdraw

POST   /api/v1/works/:id/chapters
PATCH  /api/v1/chapters/:id
POST   /api/v1/works/:id/reorder-chapters
GET    /api/v1/chapters/:id/revisions
POST   /api/v1/chapters/:id/restore-revision

GET    /api/v1/works/:id/feedback-preferences
PATCH  /api/v1/works/:id/feedback-preferences

POST   /api/v1/works/:id/contributors/invitations
PATCH  /api/v1/works/:id/contributors/:pseudId

GET    /api/v1/drafts/posts
POST   /api/v1/drafts/posts
DELETE /api/v1/drafts/posts/:id
```

## 8.8 Activity status and WIP honesty

Readers invest in works that stop. The archive states what it knows rather than leaving a reader to infer it from a date.

Activity status is derived and displayed alongside completion:

```text
Activity: active | slow | dormant | concluded
```

- `active` — updated within three months. `slow` — three to twelve months. `dormant` — over twelve months. `concluded` — the work is marked complete.
- Derived status is **information and never a penalty.** It changes no ranking, award, credit, badge or trust outcome, and a dormant work keeps everything it earned.
- **An author-set state always wins, except for the `M45-76` automatic path below.** `hiatus` and `abandoned` (§8.2) override the derived reading, and a work marked complete is `concluded` regardless of when it was last touched.
- **Amended 2026-11-24 (`M45-76`): automatic abandonment is the deliberate exception.** A published work whose completion is `in_progress` or `hiatus` and which has no story activity for `[works].auto_abandon_after_months` (default 4) is marked `abandoned` by the sweep, with `completion_source = 'sweep'`. A later story update returns it to `in_progress`. A source that says complete concludes it instead. This is a real state change, not a derived reading; it is reversible, provenance-carrying, and never a ranking penalty. See `docs/spec-amendments/automatic-work-lifecycle.md`.
- Readers may filter dormant and abandoned works out of search, saved views (§14.2) and recommendations, and **the filter is off by default.**
- A "likely complete" note may be offered for a work that has not been updated but reads as finished — no open threads, a completion-shaped structure, and the author's own completion field unset. It is a suggestion to the author and never a claim shown to readers as fact.
- After a long inactivity period the author receives **one** notice they can opt out of: whether the work is still going, and an offer to mark it hiatus or abandoned. It is sent once, never repeated on a schedule, and carries no guilt framing (§28.10). Declining is silent and permanent. **Not yet wired (`M45-76.4`, 2026-11-24):** the automatic lifecycle ships the state, provenance and reversible door first; the one-notice email is a named debt, not a claim that it exists.
- The notice never appears on a work whose author has disabled notifications, and never during a configured quiet period.

## Acceptance

- Concurrent edits return conflicts.
- Revision restoration creates a new revision.
- Public readers never receive unpublished revisions.
- Repeated publication with one idempotency key does not duplicate notifications.
- Pseud switching does not change ownership.
- Invitations identify the exposed pseud.
- Feedback preferences apply before comments are stored.
- Post drafts survive session loss.
- Scheduled posts fail gracefully on positivity classification issues.

---

# 9. Milestone 4: Reader, Ratings, Reactions, History, and Goals

## 9.1 Routes

```text
/works/:id
/works/:id/chapters/:chapterId
/works/:id/download
/works/:id/comments
/works/:id/reviews
/series/:id
```

Private imported content uses authenticated library routes.

## 9.2 Reader features

Chapter navigation, whole-work mode, table of contents, typography settings — font family (including accessible and dyslexia-friendly options), size, line height, justification — light/dark/sepia/high-contrast themes, width/line-height controls, distraction-free mode, spoiler reveal, progress, private notes, search within current work, reading-time estimates, end-of-work actions.

**Text-to-speech.** The reader can have any chapter read aloud. The default engine is the browser's own speech synthesis — free, offline, and no text leaves the device. Where an AI provider is configured, a higher-quality voice is available as a metered AI task (§23.7) under the budget guardrails (§22.11): it quotes before it runs, and it never produces a stored audiobook the author did not publish. A published podfic or audiobook unit (§30.1) always takes precedence over generated speech. TTS output is never stored as a work, never indexed, and never federated.

**Reader layout persistence.** Paged, continuous and whole-work modes are saved per reader and per work, not per browser: a work read in one layout stays in that layout on the next device. Typography is remembered per work as well, because a work read in a right-to-left language and a work read in English do not share one setting.

**Custom reader CSS.** A reader may supply free-form CSS scoped to the reading surface, sanitized by the same pipeline as marketplace themes, opt-in and warned about. It is the cheapest honest answer to "customize my reading experience" and is off by default.

Long works must not require rendering every paragraph at once.

## 9.3 Progress

Store `work_or_library_item_id`, `chapter_id`, `content_revision`, `paragraph_anchor`, `position_fraction`, `updated_at`, `device_id`.

Use stable paragraph anchors where possible with approximate fallback after content changes. When devices disagree, present a choice.

## 9.4 Quick reactions

One-click labeled reactions on chapters and works:

- "made me cry"
- "the banter!"
- "I need more of this"
- "this scene!"
- "comforting"
- "worldbuilding!"
- Additional labels defined by the extension marketplace over time.

Reactions:

- Do not require typing.
- Are subject to the author's feedback preferences.
- Aggregate publicly if the author permits.
- Count once per reader per target.
- Bypass the positivity filter (they are pre-classified positive).

**Storage and gate.** A quick reaction is `(work, pseud, label)` with one row per reader per label
per work, so "count once per reader per target" is the primary key rather than a deduplication rule
someone has to remember. The label is a slug from the §9.4 vocabulary and is refused if it is not
one of them — the free-text column is how a reaction bar fills with typos that each count once.

The bar appears when the author's feedback preferences allow feedback: `work_feedback_preferences
.comments_enabled`, falling back to `feedback_preferences.comments_enabled`, falling back to
enabled. That is the only preference the schema carries today, and a reaction is feedback; an
author who has turned feedback off does not get a bar they did not ask for. Reads of the aggregate
answer `enabled: false` rather than an error, so a reader sees nothing rather than a refusal.

Aggregates are public (`{label, count}` per label that has at least one vote) and carry no
count of who reacted; the reader's own labels are returned separately and are the only part scoped
to them.

## 9.5 Ratings and reviews

Support optional 1–5-star personal rating, optional written review, spoiler marking, edit and delete, independent rating/review visibility, reporting and blocking, inclusion in personal discovery only under the relevant learning setting.

Defaults:

- Ratings are private.
- Written reviews remain private until explicitly published.
- Public review identity is the active pseud.
- Private ratings never contribute to public averages.

Public aggregate ratings include only explicitly public ratings, display count and method, use a minimum publication threshold, and are not a default ranking signal.

Work owners may disable display of public rating aggregates.

Public reviews are subject to positivity filtering (Milestone 12). Low-star reviews with harsh language may be held for moderator review. A low star rating alone is not classified as destructive; the accompanying text is what triggers classification.

## 9.6 Reading history and personal analytics

```text
/library/history
/library/reading-stats
```

History contains recently opened, resumable, finished works with timestamps and removal controls.

Settings separately control progress sync, detailed history retention, personal aggregate statistics, and recommendation learning. Disabling learning does not disable resume.

Personal analytics: works marked finished, chapters read, estimated words read, approximate reading time, optional personal streak.

A **year in review** page compiles the reader's own year: works finished, words read, fandoms visited, moods most read, bookmarks added, and the authors they appreciated most. It is private by default, shareable only as an explicit action, computed from data the reader already controls, and it shares the history settings' deletion behavior: cleared history is a cleared review.

Do not count opens as proof of reading. Label estimates as such.

**Search history.** A signed-in reader's last 20 *distinct* searches, kept per pseud and visible
only to that pseud. A repeated query moves to the front with its new result count rather than
appearing twice, a query shorter than two characters or one the query language rejected is not
recorded at all, and clearing removes every entry at once with no confirm-and-wait. Recording is
governable per pseud through `search.record_history` (default on) in the existing search-settings
surface; with it off the endpoint answers an empty list, so a reader who turns it off is not
offered a history that will not refill. It is not a recommendation input: nothing reads this table
to rank, personalise or aggregate, which is why it carries no `result_count` history and no
per-account rollup.

## 9.7 Reading goals, streaks, and gamification

### 9.7.1 Design principles

Gamification rewards the behaviors the platform wants more of: completing fiction, leaving genuine feedback, importing new sources, reading diversely, and fulfilling community demand.

Rules:

- **Never punish inactivity.** Missing a day costs nothing. Streaks reset without guilt messaging.
- **Never create anxiety.** No "your streak will break" notifications. No loss-framed language.
- **Reward quality, not volume.** Completion rates and positive feedback multiply author earnings. Raw word count and post count do not. This governs every gamification surface, not only credits: a badge, a leaderboard position, a bounty, or a credit must be earned from quality signals (§9.7.4), reader behavior, and contribution to the body of available fiction — never from output volume, tenure, or spend.
- **Episodic, never cumulative.** Recognition resets. A leaderboard period closes and a placement expires with it; a badge records that something happened once; a credit is spent. There is no XP bar, no level, no lifetime point total and no cross-surface reputation score, so a past contribution cannot compound into present standing. A per-surface signal that decays on a schedule and confers nothing — §35.2's forum karma is the existing example — is permitted precisely because it neither compounds nor authorizes anything (§9.7.5, §9.7.6, §28.10). **Streak bonuses are flat milestone payouts (e.g., +5 credits at 7 days, +15 at 30 days), never a persistent multiplier on per-action credits.** A multiplier on all engagement dilutes the taste-weighted signal by amplifying noise (off-target bookmarks, random kudos) as much as signal. A flat bonus rewards the habit of showing up without distorting per-action economics. (See §9.7.1 for the full rationale and the narrow login-only multiplier alternative.)
- **Recognition, never a gate.** A badge, a leaderboard placement, or a credit balance never gates a feature the free core provides (§0.3), never rank-gates participation, and never confers governance authority (§19.1).
- **Credits and trust are separate.** Earning credits never advances trust level. Trust requires reviewed conduct.
- **Admin taste is invisible.** The taste multiplier affects author credit amounts silently. No user-facing label, breakdown, or hint reveals the administrator's preferences.

### 9.7.2 Daily login and action credits

**Login bonus:**

| Action | Credits | Notes |
|--------|---------|-------|
| Daily login | 5 | Once per calendar day (user's timezone). Flat rate regardless of streak length. |

**Daily action credits:**

| Action | Credits | Daily cap | Notes |
|--------|---------|-----------|-------|
| Read a chapter | 1 | 10/day | Once per unique chapter per day. Minimum 30 seconds on page or scroll depth threshold. |
| Leave a quick reaction | 1 | 5/day | Pre-classified positive. |
| Leave a positive comment (delivered) | 2 | 3/day | Must pass positivity filter and reach the author. |
| Leave a constructive review (delivered, author opted in) | 3 | 1/day | Higher reward for effort. |
| Post in a forum | 1 | 5/day | Minimum 100 characters. |
| Create a forum topic | 2 | 2/day | |
| Bookmark a work | 1 | 5/day | Private or public. |
| Import a work | 2 | 5/day | Unique source key per day. |
| Import from a new source (first time ever) | 10 | 1/day | One-time per source domain. |
| Fulfill a wishlist item | 15 | 1/day | Requester must confirm match. |
| Complete a translation chapter (approved) | 5 | 5/day | Human-reviewed. |
| Vote on a subforum proposal | 2 | 5/day | Governance participation. |

**Daily action cap:** 50 credits total from daily actions (75 for Author subscription, 100 for Curator/Patron).

### 9.7.3 Reader completion credits

| Action | Credits | Notes |
|--------|---------|-------|
| Mark a work as finished | 5 | Once per work per pseud. Minimum time-on-page enforced. |
| Finish a work under 10k words | 3 | Bonus for short complete fiction. |
| Finish a work over 100k words | 10 | Bonus for long fiction commitment. |
| Finish a work in a new fandom | 3 | Cross-fandom discovery. |

**Monthly cap:** 200 credits from completion bonuses.

**Quality gate:** A work counts as "finished" only if the reader spent a minimum time proportional to word count. Opening the last chapter and immediately marking finished does not count.

### 9.7.4 Author credits

Authors earn credits when readers engage with their work.

**Base author rewards:**

| Event | Credits to author | Notes |
|-------|-------------------|-------|
| Unique reader reads a chapter | 1 | Once per reader per chapter. Capped at 50 unique readers/day per work. |
| Reader completes the work | 5 | Once per reader per work. |
| Reader leaves a quick reaction | 1 | Per reaction per reader. |
| Reader leaves a positive comment | 2 | Per delivered positive comment. |
| Reader bookmarks the work | 1 | Per unique reader. |
| Reader adds to a public collection | 2 | Per collection. |

**Quality multiplier:**

```text
quality_multiplier = 1.0
  + 0.3 × completion_rate_bonus    (if >60% of starters finish)
  + 0.2 × positive_feedback_bonus  (if >80% of feedback is positive)
  + 0.2 × reread_bonus             (if >10% of readers return)
  + 0.1 × bookmark_rate_bonus      (if >15% of readers bookmark)
```

Range: 1.0x to 1.8x. Recalculated weekly from the previous 30 days. Minimum 10 readers before quality signals activate. New works start at 1.0x.

**Demand multiplier (silent):**

```text
demand_multiplier = 1.0
  + 0.25 × admin_taste_affinity
  + 0.15 × wishlist_demand
  + 0.10 × search_demand
```

Range: 1.0x to 1.5x. The admin taste component is **never disclosed**. Authors see only their total credits and the quality multiplier breakdown. The demand multiplier is folded silently into the total.

**What the author sees:**

```text
"Your work earned 180 credits this week."
"Quality bonus: +50% (high completion rate, positive reader feedback)."
```

No mention of "trending category," "demand bonus," "admin taste," or any label that hints at the administrator's preferences. The quality multiplier breakdown is shown because it is actionable and based on public reader behavior. The demand multiplier is not shown because it contains the private taste signal.

**Author credit caps:**

| Cap | Limit |
|-----|-------|
| Per work per day | 100 credits |
| Per author per day | 300 credits |
| Per author per month | 5,000 credits |

**Pseud isolation:** Pseuds on the same account do not generate author credits for each other's works.

### 9.7.5 Leaderboards

**Time windows:** Daily (resets midnight UTC), Weekly (resets Monday 00:00 UTC), Monthly (resets first of month).

**Categories:**

| Category | Metric |
|----------|--------|
| Top Completed Reads | Works marked finished |
| Top Positive Feedback | Positive reactions + comments received |
| Top Completion Rate | % of readers who finish (min 10 readers) |
| Top Wishlist Heroes | Wishlist items fulfilled |
| Top Translators | Approved translation chapters |
| Top Curators | Quorum votes cast, tag proposals approved |
| Top Importers | Works imported from new sources |
| Top Discoverers | Unique fandoms/moods read |

**Deliberately absent:** most words written, most posts, most kudos given, longest streak, and every ranking whose metric is output volume. A category's metric must be a quality signal (§9.7.4) or a declared public topic (§0.4.1).

**No all-time board.** Every category is windowed — daily, weekly, monthly — and a placement expires with its window. There is no all-time board and no cumulative score, so winning a period is a moment rather than an asset (§9.7.1's episodic rule). A period's reward is paid once and the board starts empty.

**Display:**

- Top 20 per category per time window.
- Users see their own rank even if outside top 20.
- **Opt-out:** all users appear by default. Users may hide themselves from public leaderboards in settings. Hidden users still earn leaderboard credits.
- Each entry shows pseud name and metric value only.
- Accessible from `/leaderboards` and as a dashboard widget.

**Leaderboard rewards:**

| Placement | Credits |
|-----------|---------|
| 1st | 50 |
| 2nd–3rd | 25 |
| 4th–10th | 10 |
| Participation (score > 0) | 2 |

Paid at the end of each period.

### 9.7.6 Badges

**Milestone badges (one-time, permanent):**

| Badge | Condition | Credit bonus |
|-------|-----------|-------------|
| First Words | Publish first work | 20 |
| First Finish | Mark first work finished (reading) | 10 |
| First Import | Import first work | 10 |
| First Translation | Publish first approved translation | 30 |
| First Fulfillment | Fulfill first wishlist item | 25 |
| First Review | Leave first constructive review | 10 |
| First Quorum | Cast first governance vote | 15 |
| Centurion Reader | Finish 100 works | 50 |
| Prolific Author | Publish 10 complete works | 50 |
| Polyglot | Read works in 5 languages | 30 |
| Explorer | Read works in 10 fandoms | 30 |
| Tastemaker | 50 of your bookmarks also bookmarked by others | 30 |
| Wishlist Hero | Fulfill 10 wishlist items | 50 |
| Bridge Builder | Read in 5 previously unread fandoms | 20 |

**Recurring badges (earned multiple times, display "Awarded ×N"):**

| Badge | Condition | Credits per award |
|-------|-----------|------------------|
| Daily Reader | Read 5+ chapters in a day | 2 |
| Week in Books | Read every day for 7 days | 5 |
| Feedback Star | Receive 20 positive reactions in a week | 5 |
| Completionist | Finish 5 works in a month | 10 |
| Challenge Finisher | Complete a writing or reading challenge | 15 |
| Leaderboard Top 10 | Place top 10 on any leaderboard | 10 |
| New Source Pioneer | Import from a previously unimported source | 15 |
| Demand Responder | Fulfill a wishlist item with 10+ votes | 20 |

**Seasonal badges (limited-time, display year/season):**

| Badge | Condition | Notes |
|-------|-----------|-------|
| Summer Reader [Year] | Finish 20 works during summer event | Unique per season |
| Holiday Writer [Year] | Publish during winter challenge | Unique per season |

Seasonal events run for 4–8 weeks with boosted multipliers (1.5x completion credits) and unique badges. They are announced in advance and entirely optional.

**Badge display:**

- Appear on public profile if user chooses to display them.
- Each badge shows icon, name, and **"Awarded ×N"** count.

**As built (2026-11-02, `M47-14`).** One badge ships: **First Words** — publish your first work, 20
credits — because it is the only milestone in the table whose condition this build can measure
without inventing a signal first. It is awarded from `publish_work`, *after* the publication
transaction commits: the bonus is an economy write of its own, and one inside the transaction would
let a ledger failure roll back a publication the author had already been told succeeded.

| property | how |
|---|---|
| one award per account | `UNIQUE (account_id, badge)` — a replay is `ON CONFLICT DO NOTHING` |
| the bonus is paid once | `post_transaction`'s idempotency key is `badge:<slug>:<account>` |
| the bonus is not recomputed | `badge_award.credits` records what was paid, not what the constant says now |
| "new author" is not a column | derived from the published-work count on every read |

**"If user chooses to display them" is not built.** There is no per-pseud preference to hold that
choice, and a boolean nothing can set is a control with no reader; the profile's own
`discoverability = hidden` already hides the page and everything on it. Recorded in
`docs/known-gaps.md` as `M47-G03` rather than half-built.

`Awarded ×N` applies to §9.7.6's *recurring* badges; the milestone badges on this list are one-time
by definition, so a count is `×1` and the profile shows the name alone.

- Global award count visible in the badge catalog ("Awarded 142 times across all users") to show rarity.
- Users feature up to 6 badges on their profile.
- Badge catalog at `/badges` with all available badges, conditions, and global counts.
- No badge gates a feature. No badge grants trust.
- **Badges are achievements, not levels.** A badge count is never summed into a rank, never orders a leaderboard, and never becomes a lifetime tally: a badge records that something happened once (§9.7.1).

### 9.7.7 Streaks

- Reading streak: consecutive calendar days reading at least one chapter.
- Writing streak: consecutive days saving at least one draft edit.
- **Private by default.** Public display opt-in.
- No credit multiplier for streak length.
- No "streak will break" notifications.
- Reset message is neutral: "Your reading streak reset. Start a new one?"
- **Streak freeze:** spend 5 credits to preserve a streak through one missed day. Once per streak. Included free with Author subscription and above.
- Streak milestones trigger cosmetic badges (Week in Books, etc.).

### 9.7.8 Anti-gaming measures

| Risk | Mitigation |
|------|-----------|
| Speed-reading to farm completions | Minimum time-on-page proportional to word count. |
| Alt account reaction farming | Accounts <7 days old or TL0 don't generate author credits. |
| Self-reacting across pseuds | Same-account pseuds don't generate author credits for each other. |
| Repeated imports of same fic | Import credits only for unique source keys. |
| Low-effort forum spam | Forum post credits require 100-character minimum. |
| Quality multiplier gaming | 30-day rolling window, minimum 10 readers. |
| Wishlist fulfillment farming | Requester must confirm fulfillment matches. |
| Leaderboard manipulation | Unique-account deduplication. |

### 9.7.9 Reading goals

Reading goals remain private, opt-in, and grant nothing. They are a personal
progress display, not a source of credits.

Users may set:

- Daily or weekly reading target (chapters, words, or works).
- Progress display on personal dashboard.

The goal display shows current progress toward the user's chosen target.
Missing a target is displayed as neutral information, not failure, and meeting
one earns no credit bonus: the daily reading credit in 9.7.2 is unaffected by
whether a goal exists, so a goal can never become a way to farm credits.

**Writing goals** work the same way for authors: a daily or weekly word-count or
drafting target, progress on the author dashboard, private by default, and
granting nothing. Words outlined, drafted, or revised all count toward it,
because the goal serves the author's own pacing and not a volume metric; there
is no leaderboard for it (§9.7.5) and no credit attaches to it. Sprints
(§18.4) remain the social form of the same need; the goal is the private one.

**Writing goals** work the same way for authors: a daily or weekly word-count or drafting target, progress on the author dashboard, private by default, and granting nothing. Words outlined, drafted, or revised all count toward it, because the goal serves the author's own pacing and not a volume metric; there is no leaderboard for it (§9.7.5) and no credit attaches to it. Sprints (§18.4) remain the social form of the same need; the goal is the private one.

**As built (2026-11-02, `M47-13`).** `reading_goal` is keyed on the **pseud** and has no row until
the reader sets one, which is what "opt-in" can mean without a second opt-in flag: the absence of a
row is the absence of a goal. `PUT /api/v1/reading-goal` writes it, `DELETE` removes it, and `GET`
answers the goal with its progress in the current window.

| metric | counted from | window |
|---|---|---|
| `chapters` | `reading_progress.chapter_id`, distinct, `updated_at` in window | today / this ISO week |
| `words` | `chapter_revisions.word_count` of those distinct chapters | today / this ISO week |
| `works` | `reading_status.finished_at` in window | today / this ISO week |

Three decisions the shape forced:

- **The window is computed, never stored.** A goal does not carry a "current period" row: a stored
  one would need a sweep to roll it over, and a goal whose counter rolls over at midnight UTC is a
  goal that resets at the wrong hour for most readers. The window boundaries are returned with the
  progress so a client can say "this week" from the server's own answer rather than its clock.
- **The answer is a count, a target and a window — never a verdict.** There is no `failed`, no
  `missed`, no `streak` field and no negative word in the payload; a reader at 2 of 10 sees `2` of
  `10`, which is neutral information by construction rather than by careful wording.
- **`works` is account-scoped, and says so.** `reading_status` is keyed on the account (one shelf
  per account, §9.6), so two pseuds of one account share that number even though the goal is per
  pseud. The progress carries `scope: "account"` for that metric and `"pseud"` for the other two,
  because a per-pseud goal whose third metric silently reads another pseud's shelf would be a
  privacy bug with a tidy interface.

**Acceptance**

- Daily login credits award once per calendar day.
- Reading goals are private, opt-in, and grant nothing.
- Action credits respect daily caps.
- Completion credits enforce minimum time-on-page.
- Author credits aggregate silently with quality and demand multipliers.
- No user-facing label, breakdown, or notification reveals the administrator's taste influence.
- Leaderboards rotate on schedule and pay rewards.
- Users can opt out of public leaderboard display.
- Badges display "Awarded ×N" count and global rarity.
- Streak resets produce neutral messaging with no guilt framing.
- Streak freezes work correctly and deduct credits.
- Anti-gaming measures prevent the listed exploits.
- Credit earnings never affect trust level.

## 9.8 Views and completion rates

Aggregate view counts:

- Deduplicate repeated opens within a documented window.
- Filter known automated traffic.
- Do not claim perfect human uniqueness.
- Exclude private imports.
- Author-configurable public display.

Completion rate:

- Track fraction of readers who start a work and mark it finished.
- Author-configurable public display.
- Used as a quality signal in discovery.
- Minimum sample threshold before display.
- Never used to penalize experimental or unpublished-length works.

**Author analytics.** Each work and each pseud has an analytics view holding
only aggregate, non-identity data: reads and unique readers over time,
completions and completion rate, reactions by label, positive comments,
bookmarks, collection additions, subscriptions, downloads by format, and
reading-time distribution. Every chart states its definition and exclusions,
with the same documented semantics as §24.2's public statistics.

- No per-reader data anywhere: no reader list, no reader journeys, no
  per-identity timestamps. An author who wants to know who read their work can
  ask them, and reader privacy answers.
- Referrers are not collected by default. An operator may enable domain-level
  referrer aggregation — no full URLs, no query strings, no cross-site
  identifiers — and turning it on is recorded in the modlog (§19.12).
- The view excludes other readers' private imports of the author's work; a
  private copy someone else holds is that reader's business.
- Author analytics feeds no ranking and never surfaces a demand-multiplier
  component (§9.7.4): the charts show reader behavior, never the
  administrator's taste.

## 9.9 Reading-time estimates

Baseline: word count and configurable reading speed. Optional dialogue-density adjustment after benchmarking. Display approximate range rather than false precision. Language-sensitive tokenization where available.

## 9.10 End-of-work page

Appreciation, bookmark, rating or review, quick reactions, positive comment prompt, mark finished, next in series, another work by the author, configurable next reads, optional writing opportunity, "recommend to a friend" with personal note.

## Acceptance

- Progress survives refresh.
- Content updates do not crash resume.
- Sanitized content cannot execute scripts.
- Public eligible pages have meaningful sharing metadata and non-JavaScript content.
- Clearing history removes retained events.
- Private ratings never appear in public APIs or averages.
- Repeated refreshes do not inflate views without bound.
- Completion rate calculation excludes automated traffic.
- Missed reading goals produce no coercive notifications.
- Broken streaks produce no loss-framed messaging.

---

> **Moved 2026-12-19.** Sections §10–§27 of this file's pre-split numbering —
> Milestone 5 through Milestone 20, *Route and API Ownership*, and *Tutorial Delivery
> Plan* — now live in [`POSSIBLE.md`](POSSIBLE.md), the specification's post-Milestone-4
> half. No build reads that file. `docs/spec/` stays the citation target for every
> section (§1–27 from the vault master, §28–61 below).


# 28. Final Completion Checklist

## 28.1 Customization (Priority 1)

- [ ] Extension slot architecture from Milestone 1.
- [ ] Themes and layout presets installable from marketplace.
- [ ] Recommendation engines and recipes installable.
- [ ] Widgets composable per pseud with multiple dashboard views.
- [ ] Extension permissions require user consent.
- [ ] Paid extensions honor entitlements.
- [ ] Reset and safe mode work with broken extensions.
- [ ] Webhooks allow event-driven integration.
- [ ] Custom CSS is sandboxed against exfiltration.
- [ ] Navigation customization respects safety controls.

## 28.2 Available fiction (Priority 2)

- [ ] Paste URL, drag file, and raw text import.
- [ ] Author bibliography batch import.
- [ ] Author watches with rate-limited scheduling.
- [ ] Cross-posting to external sites.
- [ ] Preservation batches with attribution.
- [ ] Source credentials encrypted and scoped.
- [ ] Runtime source health separate from support status.
- [ ] Completion rate as quality signal.
- [ ] Mood/tone search.
- [ ] Fuzzy matching with confirmation.
- [ ] Length histogram filter.
- [ ] Editorial curator picks.
- [ ] Fandom landing pages.
- [ ] Bookmark CSV import/export.
- [ ] Non-written works — video, audio, comic, zine — are importable, searchable and readable under the instance's media policy.
- [ ] Fan-film aggregation records attribution, description, tags, characters and duration, and a reference-only instance stores no media bytes.
- [ ] Every public work URL renders a share card, and a link posted in the community previews internally without an outbound request.
- [ ] New voices and first works are surfaced by a bounded, labeled discovery slot.
- [ ] Activity status distinguishes active, slow, dormant and concluded without penalizing any of them.
- [ ] Content notes are a separate axis from tags, reader-configurable and quorum-suggestible.
- [ ] Sorts are an explicit menu, exact sorts are exact, and random paging is stable within a request window.
- [ ] Saved-search alerts run with the reader's permissions at run time, are pausable, and never reveal matching activity to authors.
- [ ] Author notes, footnotes and endnotes are editor-native blocks, collapsible in the reader, excluded from word counts, and survive export.
- [ ] Text-to-speech reads any chapter, prefers a published podfic unit over generated speech, and stores nothing.
- [ ] A year-in-review page exists, is private by default, and shares history's deletion behavior.
- [ ] Reader layout modes and typography are saved per work and per reader, not per browser.
- [ ] Custom reader CSS is opt-in, sanitized, scoped to the reading surface, and off by default.
- [ ] Accent colour is choosable independently of themes, and the appearance bundle imports and exports as one file.
- [ ] Recipes are per-surface, forkable from shipped first-party recipes, diffable before install, and overridable for-now without editing anything saved.
- [ ] The administrator-influence control is a reader-settable dial whose zero is honored everywhere influence flows, and feed reasons name the reader's own matched terms.
- [ ] Subscriptions to works, series, collections, fandoms and authors deliver update notifications without exposing the subscriber list.

## 28.3 Positive feedback (Priority 3)

- [ ] Positivity filter classifies all author-facing comments.
- [ ] Destructive comments never reach author without explicit opt-in.
- [ ] Constructive critique opt-in per work.
- [ ] Quick reactions bypass filter as pre-classified positive.
- [ ] Anonymous appreciation notes.
- [ ] Reading milestone celebrations.
- [ ] Author feedback preferences per work.
- [ ] Moderator quorum reviews held comments.
- [ ] Repeated negativity from an account triggers rate limits.
- [ ] No public downvote counts or negative review aggregates.
- [ ] Ollama supported as classification provider.

## 28.4 Admin-enjoyable without monothematic (Priority 4)

- [ ] Admin taste profile drives writing prompts and recommendations.
- [ ] Diversity budget reserved in recommendations.
- [ ] Blind-spot suggestions.
- [ ] Surprise-me mode.
- [ ] Cross-fandom dynamic matching.
- [ ] Admin wishlist items appear without ranking advantage.
- [ ] Temporary taste boosts.
- [ ] Meaningful opt-out affects all discovery surfaces.
- [ ] Request candidates match user's own content only.

## 28.5 Trust-level self-governance (Priority 5)

- [ ] TL0–TL6 trust levels based on reviewed conduct.
- [ ] Higher trust grants moderation eligibility.
- [ ] Bootstrap mode labeled honestly.
- [ ] Bootstrap-to-community transition workflow.
- [ ] Administrator override logged with reason.
- [ ] Trust cannot be purchased.
- [ ] Credits and gamification rewards never advance trust level.
- [ ] Leaderboards exist for engagement but do not determine governance authority.

## 28.6 Quorum-based moderation (Priority 6)

- [ ] Two-reviewer minimum for routine curation.
- [ ] Three-reviewer minimum for high-impact changes.
- [ ] Appeals exclude original decision-makers.
- [ ] Positivity classification overrides quorum-reviewed.
- [ ] Extension approvals require independent quorum.
- [ ] Process feedback advisory only.
- [ ] Shadowbans require quorum and expire automatically.
- [ ] DMCA counter-notices route to quorum review.

## 28.7 Translation (Priority 7)

- [ ] Interface fully translated in initial locales.
- [ ] Content translation on demand with credit cost.
- [ ] Human translations override AI translations.
- [ ] Machine translations clearly labeled.
- [ ] Author permission per work.
- [ ] Translator credit awards.
- [ ] Optional comment translation.
- [ ] Shared translation memory with opt-in contribution.

## 28.8 Revenue (Priority 8)

- [ ] Credit ledger with balanced entries.
- [ ] Free tier retains core functionality.
- [ ] Subscription tiers grant quota, not authority.
- [ ] Marketplace revenue split with developers.
- [ ] Standard queues cannot be starved by paid load.
- [ ] Wishlist bounties escrow correctly.
- [ ] Webhook idempotency.

## 28.9 Foundational protections

- [ ] Private libraries and reading history stay private.
- [ ] Pseud linkage remains hidden.
- [ ] Source credentials encrypted and scoped.
- [ ] Extensions have bounded execution at every level.
- [ ] Age policy enforced server-side.
- [ ] Child safety controls operate independently of paid features.
- [ ] Data export excludes secrets.
- [ ] Deletion propagates across systems.
- [ ] Accessibility manually verified.
- [ ] Documentation matches delivered repository.
- [ ] Presence and typing indicators opt-in per pseud.
- [ ] Reading goals and streaks produce no coercive messaging, no guilt-framed loss notifications, and no credit multipliers tied to streak length.
- [ ] Gamification rewards never reveal the administrator's taste profile through any label, multiplier name, or breakdown.
- [ ] Badge counts display "Awarded ×N" per user and global rarity.
- [ ] An instance's media hosting policy is enforced with no per-work, per-user or per-peer override.
- [ ] No embed markup authored by a user, extension or peer is rendered; only the configured provider allow-list is.
- [ ] Unfurling makes no outbound request for an unknown host.
- [ ] A share card or preview never reveals a work the viewer may not read, and never differs between "not found" and "no access".
- [ ] AI spend has a ceiling that no request, subscriber or job batch can raise.

## 28.10 Deliberately not adopted

- **XP and level progression.** Not adopted. A lifetime personal counter — XP, levels, points — is refused for the same reason this section's metric rule exists: it compounds, so it ends up rewarding tenure and volume, it demands a source for every action, and it turns recognition into a race (§9.7.1). What replaces it is episodic and needs no new vocabulary: weekly and monthly leaderboards (§9.7.5) and badges (§9.7.6).
- **Volume-based leaderboards.** No "most words written," "most posts," or "most kudos given" categories, and no operator-added category whose metric is volume — for every category, including a per-public-topic one (§0.4.1), the metric is a quality or theme signal. A volume metric in a leaderboard is a specification error, not a configuration choice. No category is all-time: a placement expires with its window (§9.7.5).
- **Reputation scores.** Not adopted. Three things are refused: a lifetime personal total (XP, levels, points); a score that spans surfaces and compounds; and any score at all — visible or not — that determines trust or governance authority. A per-surface signal that decays on a schedule, confers nothing and weights nothing — §35.2's forum karma — is the boundary case, and it stays what it already is: it displays and does nothing.
- **Coercive streak mechanics.** No guilt-framed loss notifications, no streak-length credit multipliers, no "your streak will break" push notifications. Streaks are cosmetic with optional freezes.
- **Purchased trust or governance authority.** Credits buy compute priority, not moderation power or search ranking.
- **Visible admin taste influence.** The demand multiplier affecting author credits is never labeled, broken down, or hinted at in any user-facing surface. Authors see quality bonuses based on reader behavior only.
- **A promised source count.** Counts follow verified adapter support.
- **A permanent archive of every fetched body.** Shared infrastructure may deduplicate; public preservation requires explicit workflow.
- **Credentials as an SSRF exception.** Internal-network integrations require separate configuration.
- **Popularity-based moderation verdicts.** Process feedback is advisory.
- **Invasive or exclusionary bot detection.** No default fingerprinting, blanket headless-browser bans, compulsory JavaScript for reading.
- **Coercive reading analytics.** No mandatory streaks, no guilt-framed loss warnings, no leaderboard category ranking reading volume or streak length, and no credit multiplier tied to streak length.
- **Automatic publication of AI outputs.** All translations, suggestions, and generated content require review.
- **Purchased visibility or authority.** No paid ranking, trust, or moderation.
- **Silent public visibility of hidden comments.** If a comment is hidden from the author, it is hidden from the public work page.
- **Scripted recipes.** Recipes are declarative configuration; scripting lives in the WASM extension sandbox.
- **Multi-tenancy.** One instance per deployment. Multiple communities run multiple instances.
- **Community suggestions of other users' social links.** Only the author adds their own social links.
- **NodeBB import.** Not applicable to a new platform.
- **Author social proposals as a public queue.** Suggestions may be sent privately to the author, not published.
- **A roadmap that binds the operator.** The board is advice. No rating threshold ships anything, and no ballot overturns a decision that has been made.
- **Purchased roadmap position.** Credits, subscriptions, bounties and marketplace revenue buy no rating and no card movement.
- **Published individual ballots.** Ratings are public; who voted for what is not. A vote that can be seen is a vote that can be pressured.
- **A ranked list of contributors.** The board ranks ideas and never people.
- **Automatic promotion across a threshold.** Crossing a rating promotes nothing; a person decides, in the open.
- **Re-hosting third-party media.** An instance that references media stores metadata and a reference; it never mirrors a video or audio file it was not given permission to host.
- **Storing media an instance has not agreed to host.** The hosting policy is the operator's, stated once, and no upload, import, batch, cache or peer raises it.
- **Author-authored embed markup.** A player is a configured provider on a record, never a frame, script or object inside a document.
- **Unfurling arbitrary URLs.** Only this instance's own content and sources with an adapter are resolved; a preview is never an outbound request aimed by whoever wrote the link.
- **Autoplay, and tracking before consent, in media embeds.**
- **Inferring completion from a third-party player's playback position.**
- **AI spend without a ceiling.** Every task class has a budget, and exhausting it degrades to a named non-AI behavior rather than to silence.
- **Automatic deletion of dormant accounts.** Dormancy changes quota and ends credentials; it never removes what a person wrote.
- **A card or preview that reveals a work to someone who may not read it.**
- **Media hosting as a per-work decision.** "This instance does not host media" and "this media is a work on this instance" must both be expressible, and only an instance-level policy expresses both.
- **A compatibility surface for another service's API by default.** None ships. If an instance ever needs one, §23.11 fixes its shape: a separate prefix, provenance-marked, pinned by tests, with its incompatibilities documented and no privileged path.
- **Treating an unreadable page as an outage.** §11.14 separates a source's health from the quality of what it returned; one challenge page is a rejected candidate with a reason, not a degraded source.
- **Body retention as a per-work decision.** "This instance holds the words" and "this instance knows this work exists and points at it" must both be expressible, and only an instance-level setting expresses both without making every import a decision (§11.15).
- **An aggregating instance that caches "while it is there".** An instance set to `aggregate` stores no body from any path, including a cache fill that would have been convenient.
- **A caching instance that downgrades a failed fetch into a link.** A body that could not be fetched is a failed, retryable import, not a reclassification of the work.
- **Unmoderated guest commenting.** Comments require an account; anonymous appreciation notes (§8.4) are the anonymous channel, because holding and reviewing destructive content (§12) needs an accountable identity behind the text.

## 28.11 Gamification

- [ ] Daily login credits award correctly.
- [ ] Action credits respect daily caps and anti-gaming thresholds.
- [ ] Completion credits enforce minimum time-on-page.
- [ ] Author credits include quality multiplier with visible breakdown.
- [ ] Author credits include demand multiplier with no visible trace of admin taste.
- [ ] Leaderboards rotate on schedule and pay rewards.
- [ ] Leaderboard opt-out hides user from public display.
- [ ] Badges display "Awarded ×N" and global rarity count.
- [ ] Streak resets produce neutral messaging.
- [ ] Streak freezes deduct credits and preserve streak.
- [ ] Seasonal events run with boosted multipliers and unique badges.
- [ ] Credit earnings never affect trust level.
- [ ] Same-account pseuds cannot farm each other's author credits.
- [ ] New/low-trust accounts cannot farm author credits through reactions.
- [ ] No XP, level, lifetime point total or cross-surface reputation score exists on any surface; the only permitted per-surface signal is one that decays and confers nothing (§9.7.1, §35.2).
- [ ] No leaderboard category's metric is volume, and no category is all-time (§9.7.5, §28.10).
- [ ] A badge count never sums into a rank, gates a feature or orders a leaderboard (§9.7.6).
- [ ] Under every `sort` value, the reachable set for one filter is identical (§43.3).
- [ ] No demand weight, weight component or weight-derived label appears in any response, export, error or log line (§16.16.2).
- [ ] A weighted demand result never silently overturns the unweighted one (§16.16.3).

## 28.12 Community roadmap

- [ ] A suggestion is stored verbatim before any interpretation of it.
- [ ] A suggestion is never lost because the embedding provider was unavailable.
- [ ] Daily suggestion limit applies per identity, and signing out does not reset it.
- [ ] A card's representative text is written by its first suggester and never rewritten by later joiners.
- [ ] A card carries the requests that motivated it as evidence.
- [ ] Every card starts at the configured rating and is updated by pairwise comparison, not by a count.
- [ ] A best-worst answer is translated into the full set of pairwise updates, not into one.
- [ ] Rating updates are symmetric: a winner's gain equals the loser's loss.
- [ ] The arena draws least-compared cards first so a new idea is not last for lack of exposure.
- [ ] A pair a voter has already judged is not shown to them again.
- [ ] Every stage on the board is defined as data, and every column sorts by rating descending.
- [ ] No column offers a sort mode that ignores the rating.
- [ ] Moving a card out of Ideas freezes its eligibility according to configuration, and the platform's configuration is stated on the board.
- [ ] Voting requires the configured trust level, and a refusal explains itself.
- [ ] Moving a card is gated on trust level, never on a role.
- [ ] Moving a card never changes its rating.
- [ ] Every move is recorded with its actor, its from and to stage, and a reason.
- [ ] No rating threshold ships a feature; promotion is always a person's decision.
- [ ] The changelog entry for a shipped card links to the card, and the card links back.
- [ ] Only published changelog entries are listed.
- [ ] Who voted on what is not a surface anywhere in the product.

## 28.13 Non-written works and media

- [ ] A work carries a format, and a non-written work is a full citizen of search, collections, series, challenges, comments and federation.
- [ ] An instance states its media hosting policy once, and every surface honors it.
- [ ] A fan film imports with attribution, description, tags, characters and duration, and never as a bare URL.
- [ ] A media series imports as one work with one unit per episode, reconciled against the source's stated count.
- [ ] No player frame is stored or rendered from user, extension or peer markup.
- [ ] A work with no transcript says so; a machine transcript is labeled and replaceable.
- [ ] Unreachable media is marked, not deleted.

## 28.14 Sharing and link previews

- [ ] Every public eligible work URL renders a card and the metadata that points at it.
- [ ] No card or preview exists for a work the viewer may not read, and the markup is identical to the non-existent case.
- [ ] A link to this instance's own work previews with no outbound request.
- [ ] A link to an unknown host is a plain link and triggers no fetch.
- [ ] An author can disable unfurling, and the setting is honored everywhere.
- [ ] Sharing changes no ranking signal and awards no credits.

## 28.15 Monetization, subscriptions, and scraping posture

- [ ] Work monetization follows the instance's eligibility setting, and an imported work is never monetizable in `original` mode.
- [ ] Rights assertions are demanded when `any-with-assertion` is enabled and re-demanded on price changes.
- [ ] Money earnings and credit transfers are separate ledgers, and credits are never convertible to money by the platform.
- [ ] Early-access chapters unlock permanently at `public_at`, and no previously-free chapter is ever locked retroactively.
- [ ] Entitlements survive pseud switching and pricing changes.
- [ ] Purchases, tips and patronages are private; a supporters list is opt-in and the author sees totals, never a roster.
- [ ] Paid works gain no ranking, recommendation or moderation advantage, and their comments pass the positivity filter unchanged.
- [ ] Self-purchases and same-account pseud transfers are refused.
- [ ] Subscriptions meter resource-intensive features without removing the free tier's reduced form of them.
- [ ] AI-training crawlers are disallowed by default in generated `robots.txt`, bulk text endpoints do not exist, and the author `ai_training` assertion is displayed and exported as a stated preference rather than advertised as protection.

---

# 29. Community Roadmap, Feature Consensus, and Changelog

Readers propose what the platform should build next, the community ranks the proposals against each other, and an operator moves cards across a board and ships them. The ranking does not replace the operator's judgement; it makes the community's judgement legible before the operator exercises theirs. A wish list sorted by nothing tells an operator what people said. A ranked board tells them what people chose when they had to choose, which is a different and more useful thing.

Everything in this section is subject to §0.3. Ranking here is advice, never authority: it cannot purchase, confer, or override anything the foundational protections reserve.

## 29.1 Suggestions and clustering

A suggestion is 1–1000 characters of free text.

- **The raw text is stored before it is interpreted.** It is the reader's own words and the record of what they asked for; nothing derived from it may take its place.
- **Rate limit: three suggestions per identity per rolling day.** The identity is the acting pseud for a signed-in reader and a client identifier for a guest, so signing out does not clear the allowance. The limit exists because a suggestion system without one becomes a channel for one determined voice to look like a crowd.
- **Clustering.** The text is embedded and compared against the cards still in Ideas. Within the configured distance threshold it joins that card as another voice for the same idea; beyond it, it opens a new card seeded with its own text. Clustering is what keeps a board of forty cards from being a board of four hundred, and it is what makes a card's rating mean something: one idea, ranked once.
- **A card's representative text is written once, by whoever named the idea first, and later joiners never rewrite it.** A text that drifted toward the newest suggestion would make a card's name a function of arrival order rather than of the idea, and a reader who joined a card called "Better search filters" would find it renamed tomorrow.
- **Embedding is best-effort, and its failure is not the reader's.** When the embedding provider is unavailable the suggestion is stored unclustered and the reader is told it was recorded. A suggestion is never lost because a model was down, and the stored raw text is what makes the idea recoverable — and clusterable — once the provider returns.
- **A card carries the requests that motivated it** as evidence, so its existence is the record of a real demand rather than an operator's assertion that one exists.

## 29.2 Ranking: pairwise comparison, not vote counts

Cards are ranked by a rating derived from best-worst comparison (MaxDiff) rather than by an upvote count.

- Every card starts at the configured seed rating with the configured K-factor, and the values are configuration, not constants in code.
- A voter is shown four cards and names the best and the worst. That one act becomes the full set of virtual one-to-one matches implied by it: the best beats each of the other three, the worst loses to each of the other three, and each of the two between them beats the worst, loses to the best, and draws the other.
- **Why not upvotes.** An upvote measures how many people saw an idea; it does not measure how much they prefer it. Two popular but interchangeable ideas both accumulate votes and neither is distinguished, and an idea that is widely liked but never anyone's favourite outranks the one a community actually wants built. Forcing a choice produces an ordering, which is the only thing a roadmap needs.
- **The update is symmetric.** A winner gains exactly what the loser drops, so a board cannot inflate as votes accumulate and a card's rating means the same thing in a quiet month as in a busy one.
- **The arena draws the least-compared cards first**, with a random tiebreak among them. A card's position must reflect preference rather than exposure: without this, a new idea sits last because nobody has seen it, and stays there because nobody sees a card that is last.
- A pairing a voter has already judged is not shown to them again.

## 29.3 The board, its stages, and what freezes

A card is in exactly one stage. Stages are defined as data — identifier, label, colour, board position, and whether they are open to comparison — so the board's shape is configuration rather than a list hard-coded into the interface. Board position determines left-to-right order, and the shape a deployment ships is:

| Position | Stage | Label | Open to comparison |
|---|---|---|---|
| 1 | `up_next` | Up Next | no, by default |
| 2 | `in_progress` | In Progress | no, by default |
| 3 | `finished` | Finished (not yet shipped) | no, by default |
| 4 | `shipped` | Shipped | no, by default |
| 5 | `medium_term` | Medium-term | no, by default |
| 6 | `long_term` | Long-term | no, by default |
| 7 | `idea` | Ideas | yes |
| 8 | `rejected` | Rejected | no |

- **Moving a card out of Ideas freezes it by default**, so a decision the operator has already made cannot be dragged around afterwards by traffic that arrives later. A deployment may open every stage except Rejected, so consensus keeps accumulating on planned work; whichever it does, the board says which, because a reader who cannot tell whether their vote still counts has been told nothing.
- **Every column sorts by rating, descending, and no column offers a mode that ignores it.** A "popular" sort beside a rating sort would mean two answers to the same question, and the one people clicked would become the real one.
- **The rating is shown on the card.** A board that ranks by community preference and hides the preference asks readers to take the ordering on faith.
- Categories (search, scraper, social, reader, admin, recs, general, and their labels) are defined as data as well and filter across all columns rather than within one.
- Rejected is reachable and carries a reason. A suggestion system that cannot say no teaches readers that their ideas were not read.

## 29.4 Who may vote, who may move, and what a move means

- **Voting requires the configured minimum trust level** (§19.1), and a reader below it is refused with an explanation rather than shown a ballot that will be discarded.
- **Moving a card is gated on trust level, not on a role.** The platform has no role column; the gate is the same trust ladder that governs every other curation tool, and it is set high enough to be a deliberate appointment rather than a consequence of participation.
- **A move never changes a card's rating.** The community's ordering and the operator's decision are separate facts, and a system that adjusted the rating to match the stage would have quietly replaced the first with the second.
- **Every move is recorded** with its actor, the from and to stage, and a reason, in the same public log that moderation actions use (§19.12). A roadmap whose cards move with no record invites the belief that they move for reasons nobody will name.
- **No rating threshold ships a feature.** Crossing a number promotes nothing; promotion is always a person's decision, taken in the open.

## 29.5 Changelog

Shipped work is announced, and the announcement is linked to the demand that produced it.

- An entry has a date, a title, a body, one of three kinds — New, Improved, Fixed — and an optional link to the card it shipped.
- Entries have a draft and a published state, and only published entries are listed.
- **The link is bidirectional**: a shipped card points at the entry that shipped it and the entry points at the card. The purpose is that a reader who voted for something can find out what became of it without asking, which is the difference between a roadmap and a suggestion box.

## 29.6 Privacy

- **Which reader voted on what is not a surface anywhere in the product.** Ratings are public; individual ballots are not. A visible vote is a vote that can be socially pressured, and a roadmap where readers can see each other's choices ranks the ideas that are safe to endorse rather than the ones people want.
- A suggestion is attributed to a pseud and the pseud's linkage rules apply as everywhere else (§7.2). A reader can see their own suggestions; nobody can see another reader's ballot.
- The board is not a place for the demand multiplier or the administrator's taste profile to be inferred (§0.3). Board order derives from reader comparisons and from nothing else.

## 29.7 Data model

| Table | Holds |
|---|---|
| `feature_clusters` | One card: representative text, its embedding, its rating, how many comparisons it has taken part in, how often it was named best and worst, its stage, its category, and its provenance. |
| `feature_suggestions` | One raw suggestion: its text, its identity, when it was made, and the card it landed on or none if it could not be clustered. |
| `feature_votes` | One ballot: the cards it compared, which was named best and worst, and who cast it — retained so a voter is not shown the same pairing twice, and not exposed. |
| `roadmap_stage_events` | One move: the card, the from and to stage, the actor, the reason, and when. |
| `roadmap_changelog` | One entry: title, body, kind, the card it shipped, its author, and its published state and moment. |

Counts and ratings are ordinary columns, not derived views: a rating that had to be recomputed from every ballot would make the board's cost grow with the community's engagement, which is the opposite of what a growing community needs.

## 29.8 API

| Method | Path | Purpose | Minimum trust |
|---|---|---|---|
| POST | `/api/v1/roadmap/suggestions` | Record a suggestion and cluster it if possible. | any reader (rate limited) |
| GET | `/api/v1/roadmap/arena` | Return the cards to compare next. | any reader |
| POST | `/api/v1/roadmap/arena/votes` | Record a best-worst ballot and apply its rating updates. | voting minimum |
| GET | `/api/v1/roadmap/features` | List cards by stage and category, rated descending. | any reader |
| GET | `/api/v1/roadmap/board` | Every column, grouped and rated descending. | any reader |
| PATCH | `/api/v1/roadmap/features/{id}` | Move a card between stages with a reason. | curation minimum |
| GET | `/api/v1/roadmap/changelog` | Published entries, newest first. | any reader |
| POST | `/api/v1/roadmap/changelog` | Write an entry, optionally linked to a card. | curation minimum |

## 29.9 Acceptance

- A suggestion is readable in its own words after a clustering failure, and clusters correctly once embedding succeeds.
- A best-worst ballot moves all the ratings the pairing implies, and the sum of gains equals the sum of losses.
- A card moved out of Ideas is no longer drawn by the arena under the freezing configuration, and remains available to it under the open one.
- A reader below the voting minimum is refused, and the refusal explains the requirement.
- A reader below the curation minimum cannot move a card, and the attempt is recorded rather than silently dropped.
- The board renders every stage in its configured order, each column rated descending, with no alternative sort.
- A move appears in the log with its actor and reason, and the card's rating is unchanged by it.
- A published changelog entry and the card it shipped link to each other.
- No request in this section returns a ballot cast by another reader.

---

# 30. Non-written Works, Media, and Aggregation

Written fiction is one format among several. Fan films, podfics, fan comics and zine scans are part of the same fandom, and an instance that catalogues only prose is not an archive of fandom — it is an archive of one corner of it. This milestone makes format a first-class property of a work, **without requiring any instance to store media it does not want to store**.

## 30.1 What counts as a work

Every work carries a format:

```text
Format: prose | poetry | fan_film | podfic | audiobook | fan_comic | zine_scan | interactive | other
```

A work's format determines how its units are rendered and which capabilities apply. It never determines eligibility for search, ratings, collections, series, challenges, comments or federation. A podfic is a work. A fan film is a work.

A non-written work is the same kind of record as a written one: owning pseud, contributors, tags, fandoms, characters, relationships, content notes, rating, visibility, lifecycle, completion, series and collection membership, comments, reactions, bookmarks and credit events. The differences are the unit type and the hosting policy below.

## 30.2 Hosting policy is an instance decision, stated once

Each instance declares what it will store. The setting applies to the instance, never to a request, a work or an uploader:

```text
Media hosting: host | reference | catalogue
```

- **`host`** — media bytes are uploaded, stored content-addressed, and served from this instance, under the same retention, backup and deletion rules as any other object.
- **`reference`** — metadata is stored and the media is played or opened at its origin. No bytes are ever fetched into this instance's storage: not by an import, not by a preservation batch, not by a cache, not by a federated announcement.
- **`catalogue`** — metadata only, with no playback shell embedded at all. The work page presents the work and links out.

The setting is the operator's, and an instance that chooses `reference` or `catalogue` is a complete instance: every other feature in this specification behaves identically. No work, contributor, importer, extension or federated peer may raise the setting on its own behalf. An instance set to `reference` refuses an upload rather than silently storing a file, and the refusal names the instance's policy.

This is why the preference is an instance setting and not a per-work flag. "My instance does not host media, and the fan film it aggregates is still a work" is the combination to be expressible, and a per-work flag cannot express it without turning every work into a decision somebody has to make.

Media bytes are one axis; the text of an imported work is another. This section governs the bytes and §11.15 governs the text, and the two are independent: an instance may host media while aggregating text, or hold nothing but text. They follow one principle, stated in both places because it is the same principle — the operator decides it once, and no work, uploader, importer, extension or federated peer raises it.

**The two settings deliberately do not share a vocabulary, or a number of states.** Media needed a third value: `catalogue` renders no player shell at all, which is a different thing from playing at the origin, because media has a shell to omit. Text has no shell to omit — a work whose body this instance does not hold is read at its origin in the reader's own browser, and there is nothing here to render or to refrain from rendering. A third text value would be a state with no behaviour behind it, and one shared vocabulary would mean either giving text a mode it cannot act on or taking `catalogue` away from an operator who needs it. The names differ because the choices differ.

## 30.3 Media references, and where the metadata comes from

When hosting is `reference`, a media work is an external reference: a canonical URL, the source it belongs to, and the metadata this instance holds about it.

For a site with an adapter (§11.1) the adapter extracts the metadata and the reference is an ordinary imported record. For a fan film on a video platform, the adapter reads the public page and records:

- Title, as the author gave it.
- Channel or uploader, recorded as the work's attribution — never merged into a local account by matching names or handles (§11.11).
- Canonical URL and the platform's own identifier for the item.
- Duration, where the platform states one.
- Publication date, or **no date**. A guessed date is worse than an absent one.
- Description, sanitized and stored as the work's summary, with the boilerplate platforms append to descriptions removed rather than displayed.
- Thumbnail reference, subject to §30.6.
- Tags, fandoms, characters, relationships and content notes (§15.16), drawn from the description or the platform's own fields and **verified or corrected before the work is public** — by the original author if they are on this instance, otherwise by a curator. A fan film's tags are frequently empty, wrong, or a keyword wall, and an uncurated import that displays them is presenting noise as taxonomy.
- A transcript or caption track reference where one exists.

A record with only a URL is not a work. A media work becomes public only when it carries attribution, a description or a transcript, at least one fandom, and a format.

## 30.4 Units

A work's chapters generalize to units. A unit is text or media, and one work may contain both — a podfic with a text version, a fan film series with written episode notes, a comic with the author's commentary.

Each unit records its position, its title, its runtime where it has one, its own external reference or storage key, and an optional transcript.

An imported media series — a fan film in episodes, a podfic in parts — imports as one work with one unit per episode or part, discovered from the source's own listing the way chapter lists are walked (§11.7). The count is reconciled against the source's stated total, and a disagreement refuses the import naming both numbers.

## 30.5 Playback and embedding

Playback is served by this instance's own player shell. Third-party embed markup is never accepted from an author, an importer, an extension or a federated payload, and the work document schema (§8.3) stays free of frames, scripts and embedded objects: a media unit is a field on a record, never markup inside a chapter.

The shell renders a provider drawn from an allow-list that is configuration rather than code. The initial providers are those the initial adapters support; adding one is an operator decision recorded in the ADR set (§1.4).

Rules that hold for every provider:

- No autoplay, and no audio before a reader-initiated action.
- No third-party cookies or trackers before consent; a privacy-preserving embed host is used where the provider offers one.
- No tracking parameter is forwarded, and no referrer beyond the origin is sent.
- The player is replaced by a plain link when the provider is unreachable, when the reader has disabled embeds, or when the instance's hosting policy is `catalogue`. A work never becomes unreadable because an embed failed.
- A reader-level setting disables embedded players everywhere, and it is honored with no per-work exception.

## 30.6 Thumbnails, covers and caching

Thumbnail and cover references are stored, not mirrored, unless hosting is `host`. Displaying a platform thumbnail uses the provider's own image URL with a size hint, and sends nothing about the reader beyond what a plain image request carries.

Metadata extracted from a platform is cached with a short retention and refreshed through the job queue on a schedule derived from the instance's crawl policy. The media itself is never cached, never proxied, and never used to serve a byte this instance has no permission to serve. A cache miss re-fetches the page, not the media.

Search indexes hold metadata only. A private or restricted work's media reference never lands in a shared cache (§10.4).

## 30.7 Discovery, search and eligibility

Format is a filter and a facet everywhere works are filtered: search, saved views, the library, collections, series, challenges, recommendations and statistics.

Discovery is not prose-only by default. A reader who has expressed no format preference meets media works in proportion to their presence in the eligible corpus — neither buried beneath it nor promoted above it.

A media work takes part in mood search, tag search, the people directory, fandom landing pages and the recommendation engines on the same terms as a written one. The engine inputs that assume text are not applied to a work that has no words: runtime substitutes for length, and the length histogram (§15.15) uses runtime for these works rather than omitting them. Completion for a media work means the reader reached the end of the last unit, recorded by the same explicit action a written work uses (§9.8), and **never inferred from a third-party player's playback position**.

## 30.8 Accessibility

A media work states whether a transcript, a caption track, or neither is available, and the work page says which. "No transcript available" is displayed rather than omitted, because a reader who needs one is deciding whether to start.

Where a transcript exists it is readable as text on the work page and is included in full-text search for that work, under the same privacy rules as any other body text.

Auto-transcription is an AI task: it costs credits, quotes before it runs, respects the budget guardrails (§22.11), is labeled as machine-produced (§22.6), and is never presented as the author's own words. An author may replace a machine transcript with their own; the machine version is then retained as a revision rather than overwritten.

A work with neither a transcript nor a caption track is listable and searchable, and is marked in the accessibility facets so a reader filtering for transcripts can exclude it deliberately rather than by accident.

## 30.9 Aggregating media from other instances

A federated media work is announced by reference. The receiving instance applies its own hosting policy: an instance set to `host` may fetch and store media it is permitted to fetch, one set to `reference` stores the announcement and the metadata and plays at the origin, and one set to `catalogue` lists it and links out.

No instance's policy changes another's. A peer that hosts media does not cause a reference-only instance to store bytes, and a reference-only instance does not cause a peer to stop announcing.

## 30.10 Legal and takedown

Where this instance does not host the media, a takedown concerning the media itself is answered by stating that this instance holds metadata and a reference, identifying the host, and complying with any requirement that the listing itself be removed. §19.11 applies unchanged, including the counter-notice path and the modlog.

Where this instance hosts the media, the ordinary copyright workflow applies to it exactly as to uploaded text.

A media reference whose origin becomes unreachable is marked as such rather than deleted, and the work remains in the archive as a record that it existed — the same treatment §11.13 gives a vanished source.

## 30.11 API

```text
GET    /api/v1/works/:id/units
POST   /api/v1/works/:id/units
PATCH  /api/v1/units/:id
DELETE /api/v1/units/:id

POST   /api/v1/media/references
GET    /api/v1/media/references/:id
POST   /api/v1/media/transcripts/:unitId
GET    /api/v1/works/:id/transcript

GET    /api/v1/admin/media/policy
PATCH  /api/v1/admin/media/policy
```

## 30.12 Data model

| Table | Important fields |
|---|---|
| `work_units` | work_id, position, unit_kind, title, runtime_seconds, media_reference_id, chapter_id |
| `media_references` | canonical_url, source_key, provider, provider_id, duration_seconds, published_at, transcript_blob_id, availability, last_checked_at |
| `unit_transcripts` | unit_id, origin (author / machine / provided), language, blob_id, revision |
| `instance_media_policy` | hosting_mode, provider_allowlist, updated_by, updated_at |

`works` gains `format`. `chapters` remains the text unit and is referenced by `work_units` rather than replaced, so existing content and every path that reads a chapter keep working.

Where the instance hosts media, a unit's bytes live in `content_blobs` (§4.4) under a media retention class, exactly as an imported chapter's text does. `media_assets` (§4.3) is unaffected and remains what it is: assets an author uploads *about* a work, such as a cover or a mood-board image. That is a different question from media that *is* the work, and the two are deliberately not merged.

## 30.13 Acceptance

- A fan film on a supported video platform imports with title, attribution, description, duration and a canonical link, and is public only once it carries a fandom, a description and a format.
- An instance set to `reference` refuses an upload and names its policy, and no import, batch, cache or federated announcement stores media bytes on it.
- An instance set to `catalogue` renders no player and links out, and the work page remains complete.
- A media work appears in search, mood search, fandom landing pages and collections, and filters by format.
- A media work is excluded from word-count and reading-time filters, and the length histogram uses its runtime.
- Completion for a media work is recorded by an explicit reader action and never inferred from a third-party player.
- A media series imports as one work with one unit per episode, and a count disagreement refuses the import naming both numbers.
- No embed markup authored by a user, an extension or a peer is ever rendered; only the configured provider allow-list is.
- No stored page or payload contains a player frame, and the editor document schema is unchanged.
- A work with no transcript says so, and a work with one is full-text searchable through it.
- A machine transcript is labeled as machine-produced and can be replaced by the author without destroying the machine revision.
- Disabling embeds instance-wide leaves every media work readable as a link.
- Unreachable media is marked, not deleted, and the work remains in the archive.
- A takedown of non-hosted media identifies the host, removes the listing if required, and follows the §19.11 workflow including the counter-notice.

---

# 31. Sharing: Fic Cards, Unfurling, and Link Previews

Fiction is shared by link, and a link that shows a title, an author and a fandom travels where a bare URL does not. This milestone makes every shareable work render a card, and makes a link posted inside the community resolve to the work it names.

## 31.1 The fic card

Every public eligible work URL renders a card image, server-side and deterministically, for social platforms and for direct download.

The card carries: title; the authors as displayed; fandom; format; rating; completion state; length as word count or runtime; up to the configured number of content notes; the instance name and base URL; and a short link that resolves to the work.

The card is generated from the work record at request time and cached by content hash and template version, so it is stable while the work is unchanged and regenerated exactly when the work changes.

Rules:

- **Public eligible works only.** A draft, a withdrawn work, a restricted work, an unlisted work, and a work the requester may not read render no card, and the response for a non-eligible identifier is identical to the response for a non-existent one, so the endpoint is not an existence oracle (§25.2).
- **The summary appears only if the author allows it**, truncated rather than reformatted. The author controls the cover image, the summary, the content notes, and whether co-authors are named.
- **A card never un-masks an author.** A work published under a pseud the author has hidden does not name it.
- **No reader data on the card.** No reading counts, no reader identities, and no per-viewer variation that could reveal who looked.
- The image is produced by this instance, and no third-party card service receives the work's text.
- A text-only fallback describes the work for platforms that do not render images, under the same eligibility rules.

## 31.2 Sharing from the interface

A work page and the end-of-work page (§9.10) offer: copy link, open the card image, download the card, and a share action that opens the platform's own share URL for the reader's choice. **The instance never posts to a platform on a reader's behalf.** A reader's own note may accompany a shared link, bounded in length and added by the platform's composer rather than by this instance.

## 31.3 Unfurling inside the community

When a post, comment, message or profile field contains a URL, the server may resolve it into a preview card at render time. Previews are rendered server-side, so they appear without JavaScript and to every client, including the API and the federated representation.

**What is resolved, and what is not:**

- **A URL on this instance is rendered from internal data, with no outbound request.** The preview links internally and shows the work, series, collection or thread it names, respecting the reader's access: a work the reader may not read produces a preview that says a work exists and offers the link, never its metadata. This is the common case and the one that matters most — a link to a work here never leaves the instance to render, so there is nothing to scrape and nothing to leak.
- **A URL on a known source** (a site with an adapter, §11.1) may be rendered from a cached metadata record, with attribution and a link to the origin. The fetch that fills that record happens through the job queue under the source's robots and pacing rules (§11.5) and the revision cache (§10.4) — never inline, on request, in the rendering path.
- **Every other URL is a plain link.** No outbound request is made for it, ever.

That last rule is the security-relevant one and it is not a limitation awaiting a later milestone. Fetching an arbitrary URL to build a preview is an outbound request that any signed-in account can aim wherever it likes; it is the same hazard the import path closes with a pinned resolver and an explicit policy (§11.5), and a rendering path cannot apply that policy and remain a rendering path. The set of unfurlable origins is the set this instance already trusts: its own content, and sources it has an adapter for.

Further rules:

- Previews are cached per URL with the same retention as the metadata they show, and a preview of a work that has become private is invalidated rather than served.
- A preview never renders the body text of a work, a held comment, a private note, a private-library entry, a reading position or any personal statistic.
- A preview of a remote Darkhold instance's work uses that instance's own published card and metadata. One instance never scrapes another's pages to build one (§23.6).
- A preview never appears for content whose eligibility the viewer fails, and the rendered markup is identical between "does not exist" and "you may not see it".
- **An author may disable unfurling of their works**, after which the link renders as a plain link everywhere on the instance. The setting is recorded, so a later reader can see why a preview is absent.
- A shared preview is not an endorsement and is never counted as one: it feeds no ranking signal and no credit event.

## 31.4 API

```text
GET  /api/v1/works/:id/card.png
GET  /api/v1/works/:id/card.svg
GET  /works/:id/card
POST /api/v1/unfurl
GET  /api/v1/admin/sharing
PATCH /api/v1/admin/sharing
```

## 31.5 Acceptance

- A public eligible work's URL renders a card image and the Open Graph and Twitter/X metadata that point at it (§23.9).
- A draft, unlisted, restricted or withdrawn work renders no card, and its response is indistinguishable from a non-existent work's.
- A card omits the summary when the author has not allowed it, and omits a hidden pseud.
- No card or preview carries a reading count, a reader identity or any per-viewer variation.
- A link to a work on this instance renders a preview with no outbound request, verified by network assertion.
- A URL pointing at an unknown host makes no outbound request when a post containing it is rendered.
- A URL on a known source renders from cache, and the fetch that fills that cache runs through the queue under the source's pacing rules.
- A viewer without access sees a preview that reveals no metadata, and the markup matches the non-existent case.
- A preview of a work that has become private is invalidated and no longer served from cache.
- An author who disables unfurling sees plain links in the forum, in the preview and in the federated representation.
- A shared preview changes no ranking signal and awards no credits.
- A remote instance's work is previewed from its own published card, with no scrape of its pages.

---

# 32. Generalized Media Platform: Creators, Distributors, Collections, and the Media Query API

Darkhold generalizes from "a fanfiction platform that also hosts media" to a
platform for written and recorded media of any kind — fiction, poetry, essays,
books, translations, audio, video, comics, scans, and preserved archive items —
such that it can stand in for AO3, FanFiction.net, Wattpad, StoryGraph,
Goodreads, the Internet Archive, Literotica and their peers. Every
differentiator in §0 is a default, never a casualty: positivity-first
feedback, trust-level governance, reader content controls, privacy,
quality-first curation, self-hosting. Design rationale lives in the review
note (`secondbrain: 10-projects-darkhold-platform-redesign-spec.md`) and
ADR 0019; this section is normative.

"Drop-in replacement" means three guarantees, never protocol emulation of
another site's private API:

1. **Data in.** Content migrates from peer sites through adapters (§11.1)
   and site APIs where they exist.
2. **Feature parity.** Every user-facing behavior a person relies on at
   those sites exists here in generalized form.
3. **Data out.** Everything the UI can show, the API can return: filtered,
   paginated, subscribed, and exportable. Scraping this instance is
   impossible by construction; scraping exists only in the ingestion
   direction, toward other sites.

## 32.1 Milestone 22 — media entity model

**Implement.** Migration 0024 (both dialects, per ADR 0004): `creators`
(local pseuds and external records; an external creator is never merged
into a local account by name or handle, §11.11; verification is quorum,
§19), `media_creators` attribution edges, `distributors` and
`distributorships` (who made it available, and how: published, hosted,
mirrored, preserved, narrated, translated, reprinted), `media_collections`
and `media_collection_items` (one typed-membership model for series,
anthologies, reading lists, archive collections, challenge anthologies,
preserved batches — M13 event collections keep their own tables),
`media_editions` (publication history; revisions stay the editing history),
`media_rights` (license, rights statement, lending class — `ai_training`
stays on works, §24.14), `quality_signals` (typed, sourced, recomputable,
0..=1000), and `works.format` defaulting to `prose` (§30.1's taxonomy,
widened: prose, poetry, essay, article, book, fanwork, translation, podfic,
audiobook, fan_film, video, fan_comic, comic, zine_scan, image,
interactive, dataset, other).

Domain rules in `darkhold-domain::media`: the vocabularies above with
`FromStr` round trips, creator-record consistency, quality-signal bounds.

**Acceptance.**
- 0024 applies on SQLite and PostgreSQL and the parity check passes.
- A creator record that is neither properly local nor properly external is
  refused at the edge.
- Pre-M22 works read as `format = prose` everywhere format is displayed.

## 32.2 Milestone 23 — the media query engine and API

**Implement.** One query engine behind seven doors, all returning the same
`MediaRecord` shape (id, format, title, creators, distributorships,
collections, canon, rating, warnings, dates, quality, language, status,
length/runtime, transcript availability, rights, files, canonical URL):

```text
GET  /api/v1/media                      GET  /api/v1/media/{id}
GET  /api/v1/media/{id}/files           GET  /api/v1/media/{id}/editions
GET  /api/v1/creators[/{id}][/media]    GET  /api/v1/distributors[/{id}][/media]
GET  /api/v1/media-collections[/{id}][/media]
GET  /api/v1/canons/{id}/media          GET  /api/v1/spaces/{id}/media
POST /api/v1/media/query                (complex queries as JSON)
```

Filter dimensions: quality (`min_quality`, individual signals,
`min_creator_trust`), dates (published/updated/ingested), format and media
type, rating, warnings and content notes (§15.16), completion status,
language, length or runtime, canon(s) and crossover, namespaced tags, mood
(§15), license, transcript availability (§30.8), preservation status; and
for authenticated callers, library-local filters (§14). Cursor-paginated,
stable-sorted, ETag/304 per query. Every query renders as Atom/RSS (§23.5)
and as an OPDS acquisition feed; every query can be watched by a webhook
(§21) and exported as a grant-gated bundle (§13, fair-queued §20). Public
media pages embed JSON-LD (`CreativeWork` family); `?format=dc` returns
Dublin Core.

**The ranking philosophy is filters, not scores.** A composite quality
score is instance configuration (weights documented, never purchasable,
§0.3); it powers filters and sorts but is not displayed as a public
leaderboard unless the operator chooses.

**Acceptance.**
- "All media by creator X", "all media in collection Y", and "all media in
  canon Z" are single authenticated-or-public calls, filtered by quality
  and date, cursor-stable.
- A query's ETag answers 304 when nothing eligible changed.
- A query renders as OPDS and downloads into an e-reader client without a
  bespoke client implementation.
- No response leaks media the caller is not eligible for (§7.6 on every
  door, including collection and canon scopes).
- Bulk export of a large query completes through the job queue, is rate
  limited and fair-queued, and never bypasses download grants.

## 32.3 Milestone 24 — site parity features

**Implement.** Anchored comments on any unit position — paragraph offsets
for text, timestamps for media (§12, §30.4); orphaning (a creator detaches
and the media persists under its provenance, pairing with succession
§24.15); a creator dashboard of aggregate, privacy-preserving, positivity-
framed statistics (§24.3 rules; no public shaming numbers); half-star
rating granularity as a reader setting (§9); shelf import from
Goodreads/StoryGraph CSV and works import from the Wattpad and AO3 APIs as
adapters (§11.1, ingestion only); bulk manuscript import (doc/epub/txt)
into the editor (§8); per-format reading goals (words, minutes, items).

**Acceptance.**
- An orphaned work keeps its comments, stats and editions and loses no
  eligibility; the orphaning is reversible only by quorum.
- A StoryGraph CSV import produces library states and reviews that respect
  the reader's existing ratings and dates, and refuses rows it cannot map,
  naming them.
- Anchored comments on a media unit address a timestamp, and on a text
  unit a paragraph, and both flow through the positivity filter (§12).

## 32.4 Milestone 25 — archive mode

**Implement.** Derivative pipeline over `content_blobs` (EPUB/PDF/text
renditions, OCR for scans, transcode for uploaded media) as jobs (§10.4);
full-text search joining transcripts and OCR text (§15, §30.8);
public-domain collections driven by the rights field; optional controlled
digital lending — **operator decision, default off** — with copy caps, loan
expiry, and revocation; IA-style item metadata export (Dublin Core,
§32.2); vanished-source marking (§30.10) extended to derivatives.

**Acceptance.**
- An instance with lending off serves rights metadata and refuses loan
  requests naming the policy.
- A loan grants one reader a bounded window, expires, revocates, and never
  multiplies copies beyond the configured cap.
- A scanned item with OCR text is full-text searchable and the OCR is
  labeled as machine-produced (§22.6).
- Every derivative records its parent blob checksum and re-verifies on a
  schedule.

## 32.5 Milestone 26 — adult content and audio parity

**Implement.** Adult category taxonomy as ordinary canon/tag data behind
the existing age and content-eligibility gates (§7.3, §7.6) — never
leaking into unauthenticated surfaces or feeds; author-approved TTS
narration as an edition (`narration`), machine audio labeled per §22.6/§30.8;
timestamp-anchored comments already covered by M24; gallery mechanics
(§21) applied to illustrated works.

**Acceptance.**
- An anonymous, underage, or opted-out reader meets zero adult items in
  any door, feed, OPDS catalog or search result.
- A narration edition is a first-class edition: it appears in editions
  lists, downloads as audio, and credits its narrator via
  `media_creators`.
- A TTS-generated narration is labeled machine-produced and is replaceable
  by an author recording without destroying the machine edition.

## 32.6 What this section deliberately does not do

- It does not emulate other sites' API shapes; interop is via OPDS,
  Dublin Core, JSON-LD, Atom and ActivityPub announcements (§23.6).
- It does not merge M13 event collections into `media_collections`; the
  event model stays, and a challenge anthology links across via
  `media_collections.challenge_anthology`.
- It does not display composite quality scores publicly by default, and no
  credit, payment or trust level can move any ranking signal (§0.3).
- It does not federate queries (§23.6 stays announce/notify); remote
  queries would be a scraping vector wearing a protocol.

## 32.7 Media Resilience & Availability Guarantee

Fanfic works reference external media constantly: character faceclaims on
Pinterest, moodboards on Tumblr, playlists on Spotify, reference art on
Twitter, cosplay photos on Instagram, dead links to fanart on defunct hosting
services. When these links break — and they always do — the reading experience
degrades silently. The reader doesn't know what they're missing; the author
doesn't know their work has decayed.

This section specifies a **Media Availability Guarantee System**: multi-link
redundancy with curated mirrors, continuous link health monitoring, and
community curator maintenance so readers always see a working link. When the
primary source dies, the reader is transparently served from a mirror. This is
like Wikipedia's citation preservation model (via Internet Archive) but
purpose-built for fanfic's specific media patterns.

### 32.7.1 The Media Reference Graph

Extend the existing media model with a **reference layer** that tracks every
piece of media *referenced by* a work (as opposed to media *hosted on* the
instance).

```rust
struct MediaReference {
    id: Uuid,
    perceptual_hash: PerceptualHash,        // for dedup and reverse-lookup
    content_hash: Blake3Hash,                // exact-match dedup
    media_kind: MediaKind,                   // image | audio | video | document | embed
    first_seen_at: DateTime,
    canonical_metadata: CanonicalMetadata,   // dimensions, duration, format, size
    content_notes: Vec<ContentNote>,         // NSFW, spoiler, disturbing imagery, etc.
    curator_verified: bool,
}

struct AvailabilityLink {
    id: Uuid,
    media_reference_id: Uuid,
    url: Url,
    provider: LinkProvider,                  // pinterest | tumblr | imgur | archive.org | local_mirror | ipfs | ...
    status: LinkStatus,                      // healthy | degraded | dead | quarantined | pending_verification
    last_checked_at: DateTime,
    last_healthy_at: Option<DateTime>,
    consecutive_failures: u32,
    added_by: AccountId,
    verified_by: Vec<AccountId>,             // curators who confirmed this link matches the reference
    reported_broken_by: Vec<AccountId>,      // readers who flagged it dead
    priority: u16,                            // higher = tried first (canonical > mirror > archive)
}

struct WorkMediaReference {
    work_id: Uuid,
    chapter_id: Option<Uuid>,
    media_reference_id: Uuid,
    context: MediaContext,                    // faceclaim(character_id) | moodboard | playlist | fanart | reference | inline_embed
    display_url: Url,                         // computed at render time from best available link
    author_note: Option<String>,             // "Elara's faceclaim", "chapter 3 soundtrack"
    inserted_at: DateTime,
}
```

**The three-link minimum invariant:** Every media reference must maintain
**≥3 healthy availability links** at all times, with at least one being an
**archival link** (Internet Archive, local mirror, or IPFS pin). When link
count drops below 3, the reference enters a **curator bounty state**
(see §32.7.5).

### 32.7.2 Perceptual Hashing & Deduplication

When a work is imported or an author inserts media, the system computes both
an exact content hash and a **perceptual hash** for fuzzy matching.

**Image perceptual hashing:** pHash, dHash, or wHash (configurable). Detects
the same image at different resolutions, formats, minor edits, watermarks,
compression variations. Threshold-based matching (e.g., Hamming distance ≤ 6
= same image).

**Audio perceptual hashing:** Chromaprint / AcoustID fingerprints. Detects
the same song across different bitrates, formats, minor edits.

**Video perceptual hashing:** Keyframe-based pHash sequences. Detects the
same video across encodings.

**Deduplication behavior:**

When a new URL is added, the fetcher (SSRF-safe, per existing §6) retrieves
the media, computes hashes, and checks against existing references:

- **Exact match** (content_hash identical): Attach as a new AvailabilityLink
  to the existing MediaReference. Zero new storage cost.
- **Perceptual match** (perceptual_hash within threshold): Present the curator
  with a match confidence score; they confirm or reject the linkage.
- **No match:** Create a new MediaReference.

This means **a single popular faceclaim image referenced across 500 fics has
one MediaReference and potentially hundreds of AvailabilityLinks** — one
dying link doesn't affect the others, and one new mirror benefits all 500
fics simultaneously.

**Config:**

```toml
[media_resilience]
enabled = true
perceptual_hash_algorithm = "dhash"          # dhash (implemented) | phash | whash | ahash
perceptual_match_threshold = 6                # Hamming distance
audio_fingerprint = "chromaprint"
require_curator_confirmation_below = 3        # perceptual matches with distance 3-6 need curator confirm
require_curator_confirmation_above = 0        # exact matches auto-attach
```

### 32.7.3 Reverse Media Search

Extends beyond deduplication to become a **first-class discovery feature**.

**For authors:** Upload or paste a URL → find all existing references to the
same media across the archive. "This faceclaim is used by 47 other characters
in this fandom." "This moodboard already exists with 3 healthy mirrors" →
one-click attach instead of adding a new URL.

**For readers:** Right-click any image in a fic → "Find works using this
media" → cross-work discovery. "Readers who bookmarked works using this
faceclaim also bookmarked…" → new recommendation signal (feeds into
meta-ranker as strategy `MediaReferenceCollaborative`). **Reverse-search
external images:** Paste a URL from outside the archive → find works that
reference the same image.

**For curators:** "Find all references to media hosted on tumblr.com that
haven't been mirrored in 90 days" → proactive curation queue. "Find
MediaReferences with < 3 healthy links" → curator bounty queue (§32.7.5).

**API:**

```
POST /api/v1/media/reverse-search
Body: { url: string } OR { image: base64 } OR { hash: string, algorithm: string }
Returns: { references: [MediaReference], works: [Work] }
```

### 32.7.4a Notes are links too (M45-38)

An author's note is prose, and the links in it rot exactly like an availability link: a Tumblr meta
post, a soundtrack, a reference thread. So a note's links are extracted **when the revision is saved**
and then monitored by the same pipeline, with the same status vocabulary (§32.7.4) and the same
three-strike rule. There is no second idea of what "dead" means.

- **Extraction is a write, not a read.** Re-scanning every revision on every request would make the
  reader pay for the monitor, and a link discovered on read could never have been checked.
- **A link belongs to the revision that carried it.** A corrected note is a new claim; the earlier
  row survives as evidence and stops being reported, which is what §58.3 does for routing rows and for
  the same reason.
- **`http` and `https` only, and trailing prose punctuation is not part of the URL.** `mailto:` cannot
  rot this way, `javascript:` is an attack, and `(see https://x.test/meta).` must register
  `https://x.test/meta` — a monitor that stores the `).` reports a working link dead.
- **At most twenty links per note.** A note is not a sitemap, and the cap bounds what one save can
  enqueue.

**This is not a quality signal.** A dead note link is reported to the author and to a reader who is
about to click it; it is not a ranking input, not a warning, and not a reason to hide a work (§57.4's
rule: a published verdict on an author's care is a judgement the instance does not make).

### 32.7.4 Link Health Monitoring

A background job continuously checks the health of every AvailabilityLink.

**Check cadence (adaptive):**

| Link age | Consecutive failures | Check frequency |
|----------|---------------------|-----------------|
| < 7 days old | 0 | Every 24h |
| < 30 days old | 0 | Every 3 days |
| < 90 days old | 0 | Every 7 days |
| > 90 days old | 0 | Every 14 days |
| Any age | 1 | Every 24h |
| Any age | 2 | Every 6h |
| Any age | 3+ | Every 1h until resolved |

**Failure detection:**
- HTTP status codes (4xx, 5xx → likely dead)
- Redirect chains (redirect to homepage, generic error page, "content unavailable" pages)
- Content-type mismatch (link was image, now returns HTML)
- Perceptual hash mismatch (link still returns image, but it's a different image — hijacked or replaced with a "content removed" placeholder)
- Response time > 10 seconds (degraded)
- SSL/TLS certificate failures

**Reader-reported failures:** Any reader can flag a broken link with one click.
Three unrelated reports (different accounts, different IPs) within 48 hours
triggers immediate re-verification.

**Status transitions:**

```
healthy → degraded (1-2 failures, or slow response)
degraded → dead (3+ failures over 72h, or reader reports confirmed)
dead → quarantined (dead for 30+ days, deprioritized in link ordering)
quarantined → dead (removed from active rotation but kept for historical record)
* → pending_verification (curator re-added or re-verified)
```

**Never delete dead links.** Historical record is preserved. This lets curators
later attempt recovery and provides forensic data on link rot patterns.

**Config:**

```toml
[media_resilience.monitoring]
enabled = true
check_workers = 4
respect_robots_txt = true
respect_rate_limits = true
user_agent = "Darkhold-Media-Monitor/1.0 (+https://instance.example/about/monitor)"
max_response_size_mb = 50
reader_reports_to_trigger_check = 3
reader_reports_window_hours = 48
```

### 32.7.5 Curator Role & Bounty System

Curators are users who maintain media availability. This is a new role,
distinct from Vanguard (§16.18) — Vanguards curate *taste*, Curators curate
*infrastructure*.

**Becoming a Curator:**

```toml
[media_curator]
selection_method = "trust_level"    # trust_level | admin_appointment | contribution_volume | hybrid
min_trust_level = 3                  # TL3+ can opt-in to Curator role
requires_opt_in = true               # users must actively choose the role
max_curators_per_instance = 50       # 0 = unlimited
```

**Curator credit rewards** (feeds existing economy, §9.7):

| Action | Credits | Config |
|--------|---------|--------|
| Add a new working AvailabilityLink to an under-mirrored reference (< 3 links) | 15 | `curator.mirror_add_bounty` |
| Add an archival link (Internet Archive, IPFS pin, local mirror) | 25 | `curator.archive_add_bounty` |
| Verify a link matches a MediaReference (perceptual confirm) | 3 | `curator.verify_bounty` |
| Confirm a reported broken link is actually broken | 2 | `curator.confirm_broken_bounty` |
| Rescue a dead reference (add a working link to a reference with 0 healthy links) | 50 | `curator.rescue_bounty` |
| Add content notes to a MediaReference (NSFW, spoilers, disturbing) | 5 | `curator.content_note_bounty` |
| Merge duplicate MediaReferences (perceptual confirm across two entries) | 10 | `curator.merge_bounty` |

**Standing bounties** (extension of §20.3.1):

```toml
[[curator.standing_bounties]]
name = "Mirror all Tumblr-hosted images"
criteria = { provider = "tumblr.com", healthy_links_below = 3 }
reward = 30
enabled = true

[[curator.standing_bounties]]
name = "Archive-link every reference for admin-favorited works"
criteria = { work_admin_rating_min = 4, has_archive_link = false }
reward = 50
enabled = true
```

**Anti-gaming:**
- Curator credits are capped per day (existing §9.7 caps apply)
- Adding a link that fails health check within 7 days: credits clawed back
- Perceptual confirmation requires two independent curators (2-of-N quorum)
  before crediting the second confirmer
- Curators cannot verify links they added themselves
- Self-promoted mirrors require higher quorum

### 32.7.6 Mirroring & Archival Strategies

**Automatic Internet Archive submission:** When a media reference is added
and doesn't yet have an archive.org snapshot, the system automatically submits
the URL to the Wayback Machine's Save Page Now API and adds the resulting
archive URL as an AvailabilityLink.

```toml
[media_resilience.archive_org]
enabled = true
auto_submit_on_add = true
auto_submit_on_first_failure = true      # if primary link degrades, snapshot before it dies
respect_rate_limits = true
```

**Local mirroring:** Off by default (copyright caution).

```toml
[media_resilience.local_mirror]
enabled = false
max_storage_gb = 100
max_file_size_mb = 50
image_formats = ["jpg", "png", "webp", "avif", "gif"]
audio_formats = ["mp3", "ogg", "opus"]
video_formats = []
mirror_conditions = [
  { work_admin_rating_min = 4 },
  { healthy_links_below = 2 },
]
retention_policy = "keep_while_referenced"
storage_backend = "local_fs"
```

**Copyright-respectful defaults:** Only mirrors user-generated content (fanart,
moodboards, faceclaims). Never mirrors commercial sources (Getty, Shutterstock,
official studio releases). DMCA takedown endpoint removes local mirrors on
request (does not delete the MediaReference itself).

**IPFS pinning:**

```toml
[media_resilience.ipfs]
enabled = false
pin_service = "pinata"
auto_pin_conditions = [
  { work_admin_rating_min = 4 },
  { curator_verified = true },
]
```

**Federated mirroring:**

```toml
[media_resilience.federation]
enabled = false
mirror_pool_share_percent = 5
trusted_instances = ["https://otherinstance.example"]
```

### 32.7.7 Reader Experience

The reader never sees the complexity. They see media that just works.

**Rendering pipeline:**
1. When a work is rendered, every media reference is resolved via
   `get_best_available_link(reference_id)`.
2. Returns the highest-priority healthy link, preferring: canonical original
   > curator-verified mirror > archive.org snapshot > local mirror > IPFS gateway.
3. If all links are dead, the reader sees a graceful placeholder: "This media
   is currently unavailable. [Report] [View original URL] [Search for replacement]".
4. "Search for replacement" runs a reverse image search across the archive.

**Broken link reporting UI:** A small icon next to every embedded media
element. One click reports the link as broken. Contributes to the reader's
engagement credits (small reward, capped) and triggers re-verification.

**Preload preferences (user-configurable):**

```
Settings → Reading → Media
[✓] Preload media when I open a work (default off, saves bandwidth)
[✓] Show placeholder for adult media until I click (respects age gate)
[✓] Prefer archived versions over live sources (privacy-preserving)
[ ] Only show media from local mirrors (maximum privacy, may hide some media)
```

**Privacy-preserving mode:** When enabled, the reader's browser never contacts
external hosts. All media is served through the instance's local mirror or
archive.org proxy.

### 32.7.8 Author Experience

**Media insertion UI:**
1. Author pastes a URL → system immediately checks if URL already exists as
   an AvailabilityLink → shows: "This image is already in our system with 5
   healthy mirrors. Reusing existing reference."
2. If new, system fetches and computes hashes → checks perceptual matches →
   shows: "This looks similar to an existing image (87% match). Same image?"
   [Yes] [No]
3. If truly new, system creates MediaReference and immediately submits to
   Internet Archive.
4. Author sees a health indicator: "🟢 3+ healthy links (excellent)" or
   "🟡 Only 1 link — consider adding a mirror".

**Author dashboard — Media Health:**

```
Your Works — Media Health Report

"The Long Way Home" (Chapter 1-12)
├─ 47 media references
├─ 42 references with 3+ healthy links ✓
├─ 3 references with 1-2 healthy links (needs mirroring) ⚠
├─ 2 references with 0 healthy links (broken!) ✗
└─ [View report] [Post curator bounties for repairs]
```

Authors can spend their own credits to post targeted curator bounties for
their specific works.

### 32.7.9 Import Integration

When works are imported from other archives:
1. Every media URL in the work is extracted
2. Each URL is queued for perceptual hashing and deduplication
3. Existing MediaReferences are reused; new ones are created
4. All new references are automatically submitted to Internet Archive
5. Import is not blocked on media processing (async pipeline)
6. Import summary: "23 media references processed: 18 already in system,
   5 new (submitted to archive). 2 references had no working link — flagged
   for curator attention."

**Bulk media rescue during import:**

```toml
[import.media_rescue]
enabled = true
aggressive_mirror_sources = ["wattpad.com", "fanfiction.net"]
rescue_deadline = "2027-01-01T00:00:00Z"
```

### 32.7.10 Marketplace Integration

Recalling §9.10 (marketplace), several extension types support media
resilience:

- **Media classifiers** (WASM extensions): custom perceptual hash algorithms,
  content note detectors, NSFW classifiers
- **Mirror providers** (adapters): pluggable backends for new mirror services
- **Import adapters with media rescue**: source-specific adapters that know how
  to bulk-extract media from dying platforms
- **Curator tools**: bulk-verification interfaces, batch-mirror utilities,
  forensic link-rot dashboards

### 32.7.11 Metrics & Admin Dashboard

Admin dashboard (`/admin/media-health`):

- **Overall health:** % of media references with ≥3 healthy links, trend over time
- **Link rot rate:** links dying per week, by provider (Pinterest: 2.3%/week,
  Tumblr: 4.1%/week, Imgur: 0.8%/week…)
- **Rescue rate:** how quickly curators respond to under-mirrored references
  (median time from < 3 links to ≥ 3 links)
- **Curator leaderboard:** top curators by rescues, mirrors added, verifications
- **Standing bounty status:** which bounties are active, how much paid out
- **Storage usage:** local mirror storage consumed, IPFS pins active
- **Provider reliability:** ranked list of external providers by health rate

### 32.7.12 Interaction with Existing Systems

- **Signal Weighting (§9.7.3):** Curator actions are infrastructure, not taste.
  Curator credit rewards are flat (or trust-level-scaled), not resonance-weighted.
- **Meta-Ranker (§9.10):** New strategy available: `MediaReferenceCollaborative`
  — recommends works based on shared media references.
- **Foundational Protections (§0):** Media referenced only in private/unlisted
  works is still mirrored but never appears in reverse search results visible
  to others. Media in drafts is not mirrored until publication.
- **Content Eligibility (§4):** Media inherits content notes and age-gating
  from its referencing works, plus its own content notes if added by curators.
- **Federation (§8):** Media references and health status can federate; actual
  media content does not.

### 32.7.13 Spec Addition Summary

```
§32.7 Media Resilience & Availability Guarantee
  §32.7.1 Media Reference Graph — MediaReference, AvailabilityLink, WorkMediaReference
  §32.7.2 Perceptual Hashing & Deduplication — pHash/Chromaprint, exact + fuzzy match
  §32.7.3 Reverse Media Search — author/reader/curator interfaces
  §32.7.4 Link Health Monitoring — adaptive check cadence, failure detection
  §32.7.5 Curator Role & Bounty System — new role, credit rewards, standing bounties
  §32.7.6 Mirroring & Archival Strategies — Archive.org, local, IPFS, federated
  §32.7.7 Reader Experience — transparent fallback, broken link reporting
  §32.7.8 Author Experience — media health dashboard, insertion UI
  §32.7.9 Import Integration — media rescue during imports
  §32.7.10 Marketplace Integration — classifier extensions, mirror providers
  §32.7.11 Metrics & Admin Dashboard
  §32.7.12 System Interactions
```

# 33. Consent, Integrity, and Transparency (draft v1, spec-only)

**Nothing in this section is implemented.** Milestones 27–29 were promoted on 2026-09-19 from a cross-project review (the vault notes `[[gravity-darkhold-feature-crosswalk]]` and `[[darkhold-jev-system-one-ideas]]`) after checking each item against §0–§32 rather than assuming it absent: the community roadmap and best-worst ballots already exist (§28.12, §29), canonicalization infrastructure already exists (§15.11), and a pluggable classifier with confidence scores is already anticipated (§12.2). What follows is what survived that check.

## 33.1 Milestone 27 — Permission statements, derivative lineage, and the exclusion registry

**Implement.** A **permission statement** on every work and every creator, covering podfic, translation, remix/fork, continuation, redistribution and AI training, each `yes | ask | no | unstated` and defaulting to `unstated`; editable only by the owner, and surviving orphaning and account deletion. A **derivative lineage** edge written whenever one work derives from another, carrying a relationship kind (`translation | podfic | remix | continuation | inspired_by`) and provenance; an imported work whose source states a parent carries the edge, and a parent lists its children. An **exclusion registry** naming external creators and works that must not be imported, narrated, translated, remixed or announced on this instance. Enforcement sits at every door that can create a derivative — the M25 derivative pipeline, TTS narration (M26), the M6 import adapters, the remix path, and ActivityPub announcements (§23.6) — enforced by the server and named in the refusal, never by interface alone.

**Acceptance.**
- A work stating `podfic: no` refuses a narration-edition request and names the statement; `ask` routes the request to the author rather than refusing it in the author's name.
- A remix records its parent and the parent lists the child; the edge survives orphaning (§32.3), and deleting a parent never deletes a child.
- An imported work whose source publishes a statement carries it with provenance; the instance never upgrades `unstated` to `yes`, and a source's `no` is honoured before the bytes are stored.
- A creator or work on the exclusion registry is refused at import by name.

**Deliberately out of scope:** the statement is not a licence (rights remain §32's), not a moderation tool, and not retroactive — it gates the creation of new derivatives, never the existence of existing ones.

## 33.2 Milestone 28 — Rating signal integrity

**Implement.** Trust-weighted aggregation for the ratings and reactions that feed quality signals — a fresh account's first ratings weigh less, and weights come from trust alone, never from credits, subscriptions, bounties or marketplace revenue (§0.3). Anomaly detection over the ratings stream: burst detection per work and per reviewer cohort, and per-account rating-profile outliers, feeding the existing §24.5 anomaly alerts and the §19.3 report queue rather than a parallel pipeline. Brigade early warning that marks a work's aggregate **contested** — visible to curators, never published as a public score — and pauses that work's promotion into recommendation surfaces until a quorum clears it. The honesty rules: a reader always sees their own rating unchanged, an aggregate display states when a cohort guard is suppressing a number (§24.3's k-anonymity pattern), and no individual rating is ever publicly attributed to its reader.

**Acceptance.**
- A rating burst from a fresh cohort raises a contested mark and stops promotion without hiding the work from any reader.
- Trust weighting changes the aggregate while every individual rating stays visible to the reader who made it.
- A contested work clears through quorum and resumes promotion; the clearance appears in the public log (§19.12).
- A test asserts that credits, subscriptions, bounties and marketplace revenue can change no rating weight.

**Extends:** §9.5 ratings, §9.7.8 anti-gaming (the credits half exists; this is the ratings half), §19.13, §24.5.

## 33.3 Milestone 29 — Recommendation transparency and curation labour

**Implement.** (a) **"Why am I seeing this"** on every recommendation slot in the M11 discovery surfaces and recipe dashboards: the reader-side reasons that produced the slot — taste signals, filters, the recipe stage, and the comparison that seeded it (§29.2's arena language where a preference produced it). The explanation must never reveal the administrator's taste multiplier or its breakdown (§0.3, §24.3); operator influence appears as one undifferentiated "instance curation" line. (b) A **private attention report**, off by default: what the reader read, what their own filters changed, what their own settings held back, and what instance curation did — aggregate only. (c) **Curation labour**: a tag-wrangling queue that turns canonicalization (§15.11) into visible trust-gated work — proposals (alias, merge, namespace move, canonical rename) enter a queue, trust levels gate who may propose and who may approve (§19.1), merges keep their history and stay reversible, and wrangling earns the same credits and reputation as any other curation, with the §0.3 refusal that no credit buys wrangling authority and no wrangling authority buys ranking.

**Acceptance.**
- Every recommended slot can name its reader-side reasons, and a test asserts no explanation path can surface the admin multiplier.
- The attention report is private to its reader, includes at least one "held back by your own settings" line, and stays disabled until the reader enables it.
- A tag merge requires the configured trust level, records its approver, is reversible, and appears in the public log (§19.12).
- No wrangling proposal or vote is visible in another user's surface.

# 34. Decision Services (calibrated classifiers)

Cross-cutting contract rather than a milestone: it changes how §12.2, §22.8, §11.14, §11.10, M21's saved-search alerts and §24.14 are implemented, and it exists so those features stop each inventing their own threshold and their own silent failure mode. §12.2 already anticipates "an optional AI classifier returning a confidence score"; this section states the obligations that confidence carries.

**34.1 The contract.** A decision service answers a declared question with a member of a declared answer set plus a calibrated probability — `decide(task, state) → { label, confidence }` — and never returns prose. Structured output is a schema guarantee rather than a hope: an answer outside the set is not representable, which is what makes a decision safe to place deep in a chain where a hallucination is a page failure rather than a bad paragraph. The answer set is declared per task, so a question with more than a few hundred options is narrowed by retrieval first (the §15 index), then decided.

**34.2 Providers are pluggable and optional.** §12.2's optional classifier generalises to a `DecisionProvider` configured per task: a hosted service, a local model (the Ollama path §12.2 already names), or none. With none configured, every task falls back to its deterministic path — §12.2's rules and heuristics with the wider ambiguous band — and the fallback is disclosed on `/api/v1/meta` beside the active content policy. A hosted-only task is refused by design: self-hosting (§2.4) means no task may require a third party for the instance to keep working.

**34.3 Thresholds, tail owners, and what is never decided.** Each task declares a confidence threshold and names the human path that owns the uncertain tail (§12.5 quorum, the §19.3 report queue, the curator queue), and the instance counts escalations — a classifier routing half a comment stream to moderators has automated nothing. **Never decided here:** sanctions (§19.6), shadowban (§19.7), DMCA notices (§19.11), money (§20.9), trust levels (§19.1), and the AI-training assertion as a verdict (M21 keeps it a signal). These are human by construction, and the decision surface cannot express them.

**34.4 Declared tasks (v1).**
- `positivity_class` — the §12.1 classes with calibrated confidence, so §12.3's delivery rules become threshold rules (high-confidence appreciation delivers; critique delivers only where the author opted in; the ambiguous band routes to §12.5 quorum exactly as §12.2 already states). This is the flagship: the pipeline is already specified; this is the confidence that lets delivery be trusted to it.
- `translation_quality` — p(adequate) gating auto-published machine translation, which turns §22.5's "AI never overrides human" into a threshold with human-version precedence.
- `import_outcome` — per-item import classification (§11.14) in the M5 worker, with the low-confidence tail to the batch review UI.
- `identity_match` — p(same creator) over retrieved candidates for §11.10 cross-source identity; above threshold it *suggests*, and never merges (the no-force-merge rule stands).
- `alert_match` — p(matches saved search) for M21's alerts, evaluated per new work across that reader's saved searches; a per-user threshold decides whether an alert is sent, which is what makes the alert queue affordable.
- `mood_class` — §15.8 mood/tone labels for new units and as a corpus backfill: one worker pass that turns a planned search feature on.
- `language_id` — per-unit language for transcripts and media (§30.8): a bounded choice among languages, which is exactly this shape.
- `crawler_signal` — behavioural p(crawler) at the edge for §24.14, as a second line behind the deterministic rules the posture already states.

**34.5 Batch passes produce signals, never verdicts.** The same contract run by the worker over the corpus (backfills, reindex passes). A backfilled label is metadata: it never retro-hides content, never changes an eligibility verdict on its own, and a re-run may change it.

**34.6 Audit and disclosure.** Every automated decision that changes what a reader sees is recorded — task, label, confidence, model identity and version, timestamp — operator-only, hashes and labels rather than copied text, consistent with §24.3's privacy rules and §0.3's ban on hidden influence. Where an explanation surface exists (M29's "why am I seeing this"), it may cite a decision's task and label; it may never expose the operator's weights.

**Acceptance.**
- With no provider configured, §12's classification runs on the deterministic path, the wider ambiguous band reaches quorum, and `/api/v1/meta` says so.
- No task can be invoked for a sanction, shadowban, DMCA case, payout, trust level or AI-training verdict; a test asserts the surface cannot express them.
- A comment's class and confidence are recorded, and a published delivery decision can name the class that produced it.
- Every task defaults to disabled, and an instance with all tasks disabled behaves exactly as §12.2's rules path describes.

---


---

# 35. Forum as a First-Class Surface (Milestones 31–35, repo)

The forum is not a feature bolted onto a fiction site; it is a first-class
surface of the creative ecosystem. Two design decisions drive everything in
this section:

1. **One conversation, one place.** Quick reactions and real discussion are
   different behaviors pretending to be one. Reactions are signal, not
   conversation; text discussion belongs in exactly one place — a linked
   forum thread with full infrastructure (threading, search, moderation,
   typed votes, follow/notify, federation).
2. **Typed votes with meta-moderation** (Slashdot-style) replace the generic
   like/reaction model on community surfaces, and become the positivity
   infrastructure for the work page: `well-written` and `insightful` are
   inherently positive signals; abuse is handled by meta-moderation, not by a
   text classifier on a one-click surface.

Everything here is subject to §0.3. Votes and karma never purchase trust,
moderation authority, or search ranking.

## 35.0 Work discussion modes

Each work carries a discussion mode. The instance sets a default; each author
may override per work; moderators may not override authors.

```rust
enum WorkDiscussionMode {
    ThreadOnly,    // default: typed-vote reaction bar on the work page,
                   // all text discussion in the linked forum thread
    CommentsOnly,  // inline work/chapter comments, no forum link (legacy)
    Both,          // both surfaces, admin-warned: splits conversation
}
```

- **`ThreadOnly`** — the work page shows the typed-vote reaction bar and a
  "Discuss" link to the linked thread (§35.1). No text input on the work
  page. The author follows one thread, gets one notification stream, and
  replies with full formatting and context.
- **`CommentsOnly`** — preserves the §17.1 comment surface and its positivity
  gate unchanged, for admins who prefer the classic model and do not care
  about federation of discussion.
- **`Both`** — offered as the escape hatch; the admin UI states plainly that
  it splits conversation across two surfaces.

Migration path for instances with existing comments: ship threads + reaction
bar first with `CommentsOnly` unchanged for existing works; per-work opt-in
to `ThreadOnly`; flip the instance default when the forum is mature; provide
a batch tool that converts existing comment threads into forum topics
(preserving authorship, body, and timestamps) for authors who switch.
`CommentsOnly` remains supported indefinitely for federation compatibility.

When a work federates, its discussion mode travels with the metadata so a
remote instance knows how to render the discussion surface. A `ThreadOnly`
work arriving at a `CommentsOnly` instance may show a link back to the origin
thread; local mirroring of remote forum posts into a comment thread is
best-effort and never authoritative.

The positivity pipeline (§12) still applies to every surface where readers
write text addressed to the author: work comments in `CommentsOnly`/`Both`
modes, and forum posts under the lighter forum policy (§17.2). In
`ThreadOnly` mode there is no work-page text to classify; the typed-vote
taxonomy is itself the positive-signal infrastructure, and the negative vote
types are costed and meta-moderated (§35.2).

## 35.1 Milestone 31 — Work-linked threads and the reaction bar

**Work-linked threads.** Publishing a new chapter auto-creates (or prompts
the author to create) a discussion topic linked to that work/chapter. The
work page shows a "Discuss" button with the reply count; the topic shows a
backlink card to the work. One linked topic per work by default (chapter
sections inside it), optionally one per chapter for high-traffic works.

Schema: `topic_work_links (topic_id, work_id, chapter_id NULL, unique(topic_id))`.
The link is visible wherever the topic is, including federation surfaces.

**Reaction bar.** On the work page (all modes), a typed-vote bar:

```text
[well-written: 42] [insightful: 17] [funny: 8] [disagree: 3]
                    [Discuss this chapter (47 replies) →]
```

- One vote per pseud per work, changeable, retractable.
- Vote types are the instance's configured set (§35.2), restricted to the
  positive types plus `disagree` on this surface.
- Aggregate counts are public; individual votes follow §35.2 transparency
  tiers.
- The author sees aggregated sentiment at a glance — the point of the bar is
  that the author stops wading through "great chapter!" to find substance.

**Batch migration tool.** Converts a work's comment thread into a forum
topic: comments become posts in order, authorship and timestamps preserved,
original comment soft-deleted with a tombstone pointing at the topic.
Reversible only by re-running the reverse conversion before the tombstones
are pruned.

**API.** `GET/PUT /works/{id}/discussion-mode` (author), `GET /works/{id}/reactions`
(public aggregates), `POST /works/{id}/reactions` (vote, change, retract),
`GET /works/{id}/thread` (linked topic), `POST /works/{id}/migrate-comments`
(author, batch tool). Admin config: `[forum] work_discussion_default`.

**Data model.** `topic_work_links`, `work_reactions (work_id, pseud, vote_type,
created_at, updated_at, unique(work_id, pseud))`, `works.discussion_mode`.

**Acceptance.**
- A `ThreadOnly` work page renders no comment form and shows the bar and
  Discuss link; the link resolves to the linked topic.
- Publishing a chapter creates or prompts the linked topic exactly once
  (idempotent per chapter).
- Votes are one-per-pseud, changeable, and the aggregate counts are correct
  after concurrent votes.
- The migration tool round-trips a comment thread into a topic with
  authorship and timestamps intact.
- A `CommentsOnly` work behaves exactly as §17.1 specifies today.

## 35.2 Milestone 32 — Typed votes, budgets, meta-moderation, karma

**Typed vote taxonomy.** A small fixed set per surface, configurable per
category: default `insightful | funny | interesting | well-written |
disagree`. A Critique category may configure `constructive | harsh-but-fair |
needs-sources` instead. Negative types (default: `disagree`) cost the caster
more budget. The taxonomy is data, not code.

**Vote budget.** N votes per rolling 24h window scaled by trust level
(TL1=10, TL3=30, TL5=60; configuration). Unused votes do not roll over.
Forces signal over noise; a budget-exhausted voter is told plainly.

**Meta-moderation.** TL4+ users spend meta-mod points to flag a vote as
`fair` or `unfair`. A user whose votes are consistently flagged unfair has
their **vote weight** decayed (never their ability to vote). Moderate the
moderators: weight, not voice, is the sanction.

**Transparency tiers.** Aggregate counts public; individual votes anonymous
by default; the post author may opt in to see who voted; moderators always
see; meta-mods see meta-mod actions. Consistent with §29.6: a visible vote
is a vote that can be socially pressured.

**Karma.** Forum karma is derived from received typed votes, weighted by the
caster's vote weight. Karma decays 5% per month of the receiver's inactivity
(configuration). Karma is a display signal only — it never gates trust,
moderation, search ranking, or credits (§0.3). Posting-volume leaderboards
remain not implemented (§17.10 stands); karma leaderboards are equally out.

**This replaces** the generic reaction model on forum surfaces; the existing
`reactions` table is retained for works/library surfaces that already use it.

**API.** `POST /forum/posts/{id}/vote`, `DELETE /forum/posts/{id}/vote`,
`GET /forum/posts/{id}/votes` (per transparency tier), `POST /forum/votes/{id}/meta`
(TL4+), `GET /me/vote-budget`, `GET /forum/karma` (own + public profiles).

**Data model.** `forum_vote_types (id, label, category_scope, weight, cost,
is_negative)`, `forum_votes (post_id, pseud, vote_type, weight_at_cast,
created_at, unique(post_id, pseud))`, `forum_meta_votes (vote_id, pseud,
fair, created_at, unique(vote_id, pseud))`, `forum_karma (pseud, karma,
updated_at)`.

**Acceptance.**
- Budget is enforced per rolling window and per trust level; exhaustion is
  reported, not silently dropped.
- Meta-moderation changes a caster's future vote weight, never their ability
  to cast.
- Individual votes are not exposed where the transparency tier forbids it.
- Karma decays on inactivity and never feeds trust, ranking, or credits.
- Configuring a category's taxonomy changes its surfaces without code changes.

## 35.3 Milestone 33 — Thread modes for creative work

Topic modes are data on the topic; each restructures one surface.

- **AMA / Q&A (`ama`).** Questions float to the top; the topic author's
  replies render as highlighted cards; non-author replies to questions nest
  as discussion.
- **Reading group (`reading_group`).** A schedule of sections ("Week 1:
  chapters 1–5") each unlocking on a date; participants see a progress
  tracker. Builds on §17.11 reading clubs, which keep their group machinery.
- **Critique circle (`critique`).** Private group thread mode: members post
  excerpts on a turn queue; turn order enforced; pile-on limited; quality
  gating ties into trust levels. Critique here is opt-in by joining, so the
  positivity gate's constructive-criticism opt-in (§12) is satisfied by
  membership.
- **Wiki pin (`wiki_pin`).** A collaboratively edited post pinned above the
  OP; edits pass a lightweight approval queue held by the topic author or
  group moderators. Turns long lore threads into living documents.
- **Collaborative fiction (`collab_fic`).** Posts stitch into a single
  narrative; a "compile" action renders the thread as one readable story;
  version history preserved. A thread with traction offers one-click
  **promote to work**: creates a proper work with the thread content as
  chapters, links back, and leaves the thread read-only. This closes the
  loop between community discussion and published content.
- **Prompt (`prompt`).** Posted automatically by the prompt engine
  (daily/weekly writing prompts to a dedicated category); replies are flash
  fiction; community typed-votes decide favorites; winners get badges (§28.11
  governs gamification limits).
- **Character voice (`character_voice`).** Posts render as a character from
  the poster's work (avatar and name), tagged with the character id.
  Moderation applies to the user, never the character.

**Data model.** `forum_topics.mode`, `topic_schedules (topic_id, position,
title, unlocks_at, chapter_range)`, `topic_wiki_pins (topic_id, post_id,
revision, approved_by)`, `critique_queue (topic_id, pseud, position,
posted_at)`, `prompt_posts (topic_id, prompt_date, winner_pseud)`.

**Acceptance.**
- Each mode changes exactly its own surface; a plain topic is unaffected.
- Reading-group sections are invisible and unfetchable before their unlock
  time.
- Critique turn order is enforced by the server, not the client.
- Wiki-pin edits are invisible until approved.
- Promote-to-work creates a real work owned by the thread participants under
  the author's stated permission statement (§33.1), and the thread becomes
  read-only with a backlink.
- Character-voice posts resolve to the user for moderation and blocks even
  though they render as the character.

## 35.4 Milestone 34 — Spoilers, warnings, readability

- **Spoiler-aware zones.** Per-topic spoiler scope ("spoilers through chapter
  12"); collapsible spoiler blocks (blur + click-to-reveal) in posts; a
  "catch me up" badge for readers behind the scope. Reader-side spoiler
  hiding honours the reader's own progress (§9.3), not just the topic scope.
- **Structured content warnings.** `content_warnings (post_id, warning_type,
  severity, custom_text)` with types `violence | sexual_content | self_harm |
  spoilers | custom`. Warned posts blur by default with one-click reveal;
  user prefs control auto-hide vs show per type. Shares the instance
  vocabulary machinery with §15.16.
- **Reading time estimates** from word count on topic cards and post headers.
- **Draft autosave.** Post drafts persist every 30s while composing
  (`post_drafts`, §4.6) and offer resume-on-return. Survives browser crashes.
- **Post scheduling.** `post.scheduled_at`; a background job publishes due
  posts. Useful for reading groups and serialized announcements.
- **Collapsible long posts.** Posts over ~800 words (configuration) fold
  behind "Read more"; user-configurable threshold and off switch.

**Acceptance.**
- Spoiler blocks do not leak content to screen readers when collapsed
  (`aria-expanded`, content hidden from the a11y tree).
- Content-warning blur state follows the viewer's prefs, not the poster's.
- Drafts survive a hard reload mid-composition and resume exactly once.
- Scheduled posts publish at (not after) their time, once, idempotently.
- The fold never hides the first screenful of a post.

## 35.5 Milestone 35 — Discovery, navigation, community health, federation

**Discovery.**
- **Thread summaries.** For topics over N replies, a collapsible TL;DR at
  the top, regenerated every M replies. Local LLM or opt-in external API
  under §23.7's consent and cost rules; deterministic abstention when no
  provider. Stored as `topic.summary_text` + `summary_revision`; never
  presented as author text.
- **Semantic search.** Embeddings of topic title + first post in a
  `pgvector` column (PostgreSQL deployments; SQLite deployments keep FTS
  only and say so on `/api/v1/meta`). Powers "similar threads" and
  "search by vibe". Best-effort; failure never loses the FTS path.
- **Thread forking.** A moderator (or TL4+) selects a contiguous post range
  and forks it into a new topic; originals get "moved to [link]" tombstones;
  `post.original_topic_id` preserved for audit.
- **Cross-reference cards.** Internal links to topics, works, and profiles
  auto-expand into preview cards (title, snippet, reply count, last
  activity), parsed on save and cached. Builds on §31's unfurling.
- **Best-of digests.** TL5+ or elected curators flag posts `featured`; a
  `/forum/digest` view shows them with optional editorial commentary;
  optional email newsletter under §17.5's digest rules.
- **Topic clusters.** Related topics grouped by tag overlap + semantic
  similarity, shown as "Related discussions".

**Community health.**
- **Graduated response ladder.** `verbal_warning → post_throttle (1/hour) →
  read_only (24h/72h/1w) → forum_ban → site_ban`. Each step logs to the
  modlog (§19.12) and notifies the user with the specific reason and appeal
  path. Extends §17.10 scoped sanctions with a named ladder.
- **Appeals.** Structured appeal form; appeals route to a different
  moderator than the actor (enforced by the system); outcomes tracked for
  mod accountability (§19.10).
- **Community-elected moderators.** Category-scoped elections
  (`mod_election`), winners get mod privileges scoped to that category,
  appointed through the same quorum and accountability as §17.12 fandom
  moderators.
- **Diversity of voices.** Gini coefficient of post distribution per
  category; a "dominated discussion" flag surfaces to moderators; suggested
  interventions (new-voices-only threads, slow mode).
- **Newcomer onboarding.** TL0/TL1 users get an invitation to a Welcome
  category with guided prompts.
- **Slow mode.** Per-topic or per-category rate limit: one post per user per
  N minutes (`topic.slow_mode_seconds`).

**UX.**
- **Keyboard shortcuts.** `j/k` next/prev post, `r` reply, `e` edit, `q`
  quote, `/` search; documented in a `?` modal.
- **Reading progress bar** for long topics; scroll position persists across
  loads (extends §17.3 read state).
- **Multi-language posts.** `post.language` (auto-detected or user-set);
  filter topics by language; opt-in auto-translation under §23.7.
- **Offline reading.** Service-worker cache of visited topics with a cached
  indicator; read-state syncs on reconnect (extends §13's offline rules).

**Analytics.**
- **Community health dashboard** (admin): daily active posters, new-user
  retention 7d/30d, average thread depth, time-to-first-reply, report
  volume, mod response time. Privacy-preserving per §24.3.
- **Zero-result search tracking**: log queries that return nothing; surface
  the top ones to admins weekly.
- **Activity sparklines** on topic cards (`topic.activity_history`, daily
  reply counts).
- **First-votes notification**: after a post's first N votes, one gentle
  notification to the author — once per post, never per vote.

**Federation.**
- **Per-topic federation scope**: `public | local | unlisted`
  (`topic.federation_scope`); authors choose at creation, moderators may
  override; `local` topics never leave the instance.
- **Remote profile cards** with home instance, local bio, follow button;
  cached with TTL; `Person` and `Service` actor types.
- **Federated moderation**: local ban of a remote user sends `Reject` to the
  home instance; remote reports aggregate in the mod queue with
  instance-of-origin metadata.
- **Instance reputation**: per-instance spam rate, report rate, takedown
  response time; auto-defederation below a threshold; instance health on the
  admin dashboard. Extends §23.10's instance trust relationships.
- **Federated polls**: ActivityPub `Question` objects; remote votes tallied
  locally, best-effort one-vote-per-actor across instances — the limitation
  is documented, not hidden.

**Acceptance.**
- A `local`-scoped topic is absent from every federation outbound payload.
- Forking preserves original authorship, timestamps, and an audit trail.
- The health dashboard aggregates only what §24.3 permits.
- Sparklines and reading-time come from stored data, not client estimation.
- Federated poll tallies never count one actor twice locally.
- Keyboard shortcuts are documented, discoverable, and never trap focus.

## 35.6 What this section deliberately does not do

- No general-purpose karma economy: karma decays, displays, and does nothing
  else (§0.3).
- No AI-required feature: summaries, semantic search, and translation are
  optional providers with deterministic abstention (§23.7).
- No second forum implementation: fandom spaces (§17.12), reading clubs
  (§17.11), and every mode above build on the same topics/posts machinery.
- No vote on trust: nothing in §35.2 may promote, demote, or gate a trust
  level (§19.1 owns that ladder).

---

The resulting project should be judged by these working behaviors—not by the number of screens, lines of code, imported feature names, or claims in a README.


---

# 36. Growth, Sharing & Ecosystem Expansion

> **2026-09-20 addition.** Darkhold's growth comes from sharing loops that
> turn readers into promoters, from removing every barrier to entry, and
> from community features that sustain themselves. This section makes those
> capabilities first-class.

## 36.0 Scope

Every capability here builds on existing infrastructure: the public API
(§23.1), the adapter abstraction (§11.1), the forum machinery (§17), the
media model (§30), and the recommendation engines (§16). Nothing here
reimplements what exists.

The order is implementation order, not priority order. An instance may
choose a subset; the acceptance list makes each item independently
verifiable.

## 36.1 Shareable Quote Cards

A reader selects a passage of 20–500 characters on any work page and the
instance renders it as a shareable image card. The card carries the quote,
the work title, the author pseud, and a short link or QR code back to the
work. Authors may generate them too; readers generate them more often.

**Rendering.** The instance generates the card server-side with no client-
side canvas, no DOM capture, no headless browser. The author may choose a
style; the instance offers at least three preset themes and a fandom-
themed template where one exists for the work's primary fandom. Animated
variants (subtle motion, paper texture, flickering candle) are offered for
platforms that support video or GIF.

**Watermark.** The card carries the work's short URL and the Darkhold word-
mark, small and in a corner — present, not obstructed. A reader sharing a
quote card is promoting the work; the watermark serves the promotion, not
the brand.

**Sharing.** The share sheet offers one-click posting to Twitter/X, Tumblr,
Bluesky, Mastodon, and Discord via their share URLs or intents. The image
is also available for download, so a reader may share it anywhere else
without the instance needing to enumerate every platform.

**API.** `POST /api/v1/works/{id}/quote-card` accepts `{ "start": 142,
"end": 287, "theme": "reading-room" }` and returns `{ "image_url": "...",
"short_url": "...", "qr_url": "..." }`. Authenticated or not — a quote
card is promotion, and promotion is not gated.

**Acceptance.**
- A generated card contains the exact selected text, the work title, and
  the author pseud.
- A card generated by a reader who has never logged in is still generated.
- The short URL on the card resolves to the work and deep-links to the
  quoted passage.
- No client-side canvas, DOM capture, or headless browser is used.
- A fandom-themed template, when present, is automatically selected for
  works carrying that fandom.

## 36.2 One-Click Import and Cross-Posting

A reader pastes an AO3, FFN, or Wattpad profile URL and Darkhold imports
the entire library — works, bookmarks, reading history, series membership,
co-authors, and tags. The import is a background job with a progress bar
and an email notification on completion.

**Import flow.**
1. Reader enters a profile URL or work URL.
2. The instance identifies the source (§11.1 adapter).
3. For a profile URL, the instance discovers the work list and enqueues
   an import job per work.
4. For a work URL, the instance imports that work directly.
5. The reader sees a progress page: works completed, works remaining,
   estimated time.
6. On completion, the reader's library is populated and an email is sent.

**Mirror mode.** The reader may choose "Mirror" during import: Darkhold
keeps the imported works but does not replace or hide the originals on the
source site. This is the default. The reader is never asked to choose
between Darkhold and an existing archive.

**Cross-posting.** A work published on Darkhold may be pushed to AO3,
FFN, or Wattpad if the reader holds credentials for that destination and
has configured the push. Cross-posting syncs metadata (title, summary,
tags, rating, warnings, characters, relationships) and chapters. A push
fails cleanly if the destination rejects a tag mapping; the Darkhold work
is unchanged and the reader sees which field failed.

**Acceptance.**
- An AO3 profile URL with 50 works imports all 50 within the progress
  window.
- A mirror-mode import never alters the source work.
- A cross-post to AO3 carries the summary, all tags, rating, warnings,
  and at least one chapter.
- A cross-post that fails on the destination reports the failing field
  and leaves the Darkhold work unchanged.
- A reader who has never visited AO3 may still import by pasting a URL.

## 36.3 FFN and Wattpad Source Adapters

The adapter abstraction (§11.1) is extended to support FanFiction.net and
Wattpad as import sources. The AO3 adapter (§11.7) already exists; these
follow the same contract.

**FFN adapter.** Identifies by `fanfiction.net/s/{id}` or
`fanfiction.net/u/{user}`. Fetches metadata from the work page and chapter
text from the chapter list. FFN's interface is rate-limited and unforgiving;
the adapter respects a crawl delay (configurable, default 3 seconds) and
backes off on HTTP 429. FFN does not expose a structured tag vocabulary;
the adapter maps FFN's freeform tags to the Darkhold taxonomy (§15.16)
and flags the mapping for curator review when confidence is below a threshold.

**Wattpad adapter.** Identifies by `wattpad.com/story/{id}` or
`wattpad.com/user/{user}`. Wattpad's interface is heavily JavaScript-
driven; the adapter uses the Wattpad API where available and falls back to
page scraping where it is not. Wattpad's commercial pivot has alienated
many writers; the import flow states clearly that Darkhold does not mirror
Wattpad's paywall and that imported works are freely readable.

**Acceptance.**
- An FFN adapter identifies a work URL, fetches metadata and all chapters,
  and produces a complete import record.
- An FFN adapter that receives HTTP 429 waits the crawl delay and retries.
- A Wattpad adapter produces a complete import record.
- An FFN tag that maps ambiguously is flagged for curator review rather
  than silently miscategorized.

## 36.4 Year in Review / Wrapped

Once per year (and optionally once per month for the first year to build
the habit), the instance generates a personalized stats page for every
active reader or author: words read, words written, fandoms explored,
achievements unlocked, hours spent, favorite author, most-read work,
longest streak, and a comparison to the reader's own prior period.

**Design.** The page is designed to be screenshotted. The layout is a
vertical stack of stat cards, each large enough to read at phone width.
A "Share this" action generates a single composite image suitable for
social media, with the same watermark treatment as quote cards (§36.1).

**Generation.** The review is generated by a background job in the first
week of January and on the reader's anniversary. It is available at
`/me/wrapped/{year}`. A reader who was inactive that year gets a "quiet
year" page, not an error.

**Acceptance.**
- A reader who read at least one work in the prior year has a wrapped
  page with non-zero stats.
- The wrapped page renders cleanly at 375 px width (phone).
- The shareable image includes the reader's pseudonym and the Darkhold
  word-mark.
- A reader with no activity in the prior year sees a "quiet year" page.

## 36.5 Writing Prompts Engine

Prompts are submitted by the community, voted on by the community, and
surfaced daily and weekly. A prompt may be fandom-specific or general.
Works written in response are linked back to the prompt and visible in a
prompt response feed.

**Submission.** Any authenticated user may submit a prompt. A prompt is a
short text (10–500 characters) and an optional fandom scope. Submission is
rate-limited: three prompts per pseud per rolling day.

**Voting.** Prompts are voted on with the same typed-vote system as forum
posts (§35.2). Voting is open to all authenticated users. The daily prompt
is the highest-voted prompt in the prior 24-hour window that has not been
used in the prior 7 days. The weekly prompt is the highest-voted in the
prior 7-day window not used in the prior 30 days.

**Adoption.** A user may "adopt" a prompt — a public commitment to write
for it. An adopted prompt shows the adopting pseud's name and an optional
accountability timer. Adopting earns credits; completing (publishing a linked
work) earns more and a badge (§9.7.6).

**Response feed.** Every prompt page shows a feed of linked works, ordered
by publication date. A work is linked when the author selects the prompt
at publication time or adds it later via the work editor.

**Acceptance.**
- A prompt submitted by a user appears in the voting feed.
- The daily prompt is the highest-voted unused prompt in the prior 24h.
- Adopting a prompt earns credits; publishing a linked work earns more and a badge.
- A work linked to the prompt appears in the prompt's response feed.
- A user who submits four prompts in 24 hours is rate-limited on the
  fourth.

## 36.6 Community Gift Exchanges

A gift exchange is a structured event where participants sign up with
preferences (fandoms, tropes, DNWs), the instance runs a matching
algorithm, and each participant is assigned a recipient to create a work
for. Exchanges have a signup window, a matching date, a creation window,
and a reveal date.

**Roles.** The exchange has an organizer (who configures the exchange),
moderators (who handle pinch-hits and disputes), and participants.

**Signup.** A participant signs up with:
- Fandoms they will write in.
- Tropes, characters, and relationships they are willing to write.
- Do-not-writes (DNWs) — tropes, characters, or scenarios they will not
  write.
- A minimum word count they commit to.
- An optional "letter" — a free-text description of what they'd love to
  receive, visible only to their assigned creator.

**Matching.** The matching algorithm runs after signup closes and assigns
each participant a recipient. The algorithm respects DNWs as hard
constraints. A participant with a DNW that no other participant can write
around is offered the option to withdraw without penalty. Matching is
deterministic given the participant set — re-running produces the same
assignments, so an organizer can verify before revealing.

**Pinch-hits.** A participant who cannot complete their assignment may
request a pinch-hit. Moderators assign a pinch-hitter — a volunteer who
has not already completed an assignment for that recipient. A pinch-hit
satisfies the recipient's guarantee: every participant receives at least
one work.

**Reveal.** On the reveal date, all works are posted simultaneously. The
creator is revealed to the recipient but remains pseud-anonymous to others
until the creator chooses to reveal. An archive of past exchanges is
public; works remain in the archive after the exchange ends.

**Acceptance.**
- A participant with a DNW is never assigned a recipient whose letter
  requires that DNW.
- Re-running matching produces the same assignments.
- A participant who requests a pinch-hit is assigned a pinch-hitter
  who has not already created for their recipient.
- On the reveal date, all works are posted and visible.
- A past exchange is accessible as an archive.

## 36.7 Beta Reader Marketplace

An author posts a beta request with requirements: fandom knowledge
needed, turnaround time, focus areas (grammar, characterization, canon
consistency, pacing), and word count. Beta readers browse open requests
and claim them. Both parties rate the interaction on completion.

**Request.** A beta request is a short record: the work (or a chapter
range), the focus areas, the turnaround deadline, and any fandom
prerequisites. A request may be open (anyone may claim) or by invitation
only.

**Claiming.** A beta reader claims an open request. The claim is visible
to the author, who may accept or decline. Once accepted, the beta reader
gets access to the work and a shared annotation workspace.

**Annotation.** The annotation workspace supports in-line comments on the
work body, with accept/reject workflow. An annotation is a span of text
plus a comment; the author may accept, reject, or leave each annotation
unresolved. The workspace is private to the author and the beta reader.

**Rating.** On completion (the author marks the beta complete), both
parties rate the interaction: was the feedback delivered on time? Was it
useful? The rating is visible to future authors considering that beta
reader. Ratings are never anonymous — a pseud is always attached to a
rating.

**Recognition.** The beta reader earns credits for completing a beta and the
author earns credits for leaving a rating (§20.3); neither accrues a lifetime
tally (§9.7.1). A beta reader who completes five betas with an average rating
above a threshold earns a "Reliable Beta" badge.

**Acceptance.**
- An author with a work can post a beta request.
- A beta reader can claim an open request.
- The author sees the claim and may accept or decline.
- Annotations on the work body are visible only to the author and the
  assigned beta reader.
- On completion, both parties rate the interaction and the rating is
  pseudonymous.

## 36.8 Recommendation Threads

A reader starts a "Looking for X" thread describing what they want.
Others respond with work links, upvoted by the community. The thread is
a forum topic (§17.2) with a recommendation schema on top.

**Request.** A recommendation request is a free-text description (10–1000
characters) and optional structured filters (fandom, rating, completion
status, word count range, tropes). The request is a topic with a
`recommendation_request` flag.

**Response.** A response is a post that links to a work (internal or
external) and optionally explains why it fits. Responses are voted on
with the same typed-vote system (§35.2). The requestor may mark a response
as "fulfilled" — the request is satisfied and the thread is highlighted
as answered.

**Auto-recommendation.** When a request is posted, the instance runs a
recommendation pass (§16) using the request text as the query and the
structured filters as constraints. The top results are posted as an
auto-generated response, labeled as machine-generated and not attributed
to any pseud. A reader who disagrees may downvote or reply.

**Archive.** Past recommendation threads are searchable. A reader looking
for something may find an existing thread before starting a new one. The
search interface surfaces threads by fandom, trope, and keywords.

**Acceptance.**
- A reader can post a recommendation request.
- A response can link to a work and explain why it fits.
- The requestor can mark a response as fulfilled.
- Auto-generated recommendations are labeled as machine-generated.
- A reader searching for a request finds matching existing threads.

## 36.9 Fan Art Gallery

An artist uploads fan art linked to a specific work, with the author's
permission. The art appears in a gallery on the work page and in a
standalone discovery feed. The artist retains ownership; Darkhold stores
the image and a reference to the artist's profile.

**Upload.** An artist uploads an image (JPEG, PNG, or WebP, max 10 MB) and
links it to a work. The upload requires the work author's permission: the
artist sends a request, the author approves or declines. Until approved,
the art is visible only to the artist and the author.

**Gallery.** Approved art appears in a gallery on the work page, in a
standalone feed, and in the artist's profile portfolio. The gallery is
paginated and filterable by work, artist, and fandom.

**Cover art.** The author may select any approved fan art as the work's
cover image, with the artist's permission. The cover image carries a
credit line linking back to the artist's profile.

**Discovery.** Fan art is eligible for search, mood search, and the
recommendation engines on the same terms as works (§30.7). A reader who
disables images does not see fan art in feeds.

**Acceptance.**
- An artist can upload art linked to a work.
- The art is visible to no one until the author approves it.
- Approved art appears in the work page gallery and the artist's
  portfolio.
- The author may select approved art as the work's cover, with the
  artist's permission.
- Fan art is searchable.

## 36.10 Interactive Fiction Navigation

A work with format `interactive` (§30.1) has branching chapters. The
reader navigates choices, and the instance tracks which paths a reader
has taken. The author builds the branch structure in the editor.

**Authoring.** The editor offers a branch tool: a chapter may have
multiple outgoing links, each labeled with the choice text and pointing
to the next chapter. The author may create branches, merge branches, and
visualize the structure. A branch is a directed graph, not necessarily a
tree — chapters may have multiple incoming links.

**Reading.** The reader sees the current chapter and a choice menu. Each
choice links to the next chapter. The reader may go back, undo a choice,
or jump to any previously visited chapter. A progress indicator shows the
reader's current position in the graph and how many chapters remain
reachable.

**Tracking.** The instance records which chapters a reader has visited
and which choices they made. A reader may see their path history and
restart from any point. Completion for an interactive work means the
reader has visited every chapter at least once ("all paths" mode) or
reached a designated end chapter.

**All-paths mode.** A reader may switch to "all paths" mode, which
presents chapters in a deterministic order that covers every path. The
reader's choice history is preserved; all-paths mode is a reading aid, not
a new work.

**Acceptance.**
- An author can create a work with format `interactive`.
- The editor offers a branch tool that creates chapters with multiple
  outgoing links.
- A reader sees a choice menu and navigates branches.
- The reader can go back, undo a choice, and revisit chapters.
- Completion is recorded when all chapters are visited or an end chapter
  is reached.
- All-paths mode presents chapters in a deterministic covering order.

## 36.11 Mood Journal and Mood-Based Discovery

A reader may attach a private mood tag to any work they have read: "made
me cry," "cozy," "devastating," "hopeful," "adrenaline-fueled," or a
custom label. The journal is private; no other reader sees a reader's
mood tags. The journal is the reader's own record of how fiction affected
them.

**Mood tags.** The instance offers a preset vocabulary of mood tags and
allows custom labels. A mood tag is a single label per reader per work;
changing the tag replaces it, it does not accumulate. A reader may also
attach a private note (up to 500 characters) to a mood tag.

**Search.** A reader can search their own journal: "show me everything I
tagged as 'made me cry'." The search is private and scoped to the reader's
own pseud.

**Mood-based recommendation.** A reader may ask the instance for
recommendations based on a mood: "I want to feel [cozy]." The instance
runs a recommendation pass (§16) using the mood as the primary signal.
Recommendations are drawn from works the reader has not read and are
labeled with the mood that motivated them. The reader may dismiss a
recommendation; dismissed works are excluded from future mood-based recs
for a cooling-off period.

**Acceptance.**
- A reader can attach a mood tag to a work they have read.
- The journal is private to the reader's pseud.
- A reader can search their own journal by mood.
- A mood-based recommendation returns works the reader has not read.
- Dismissed recommendations are excluded for the cooling-off period.

## 36.12 Author Analytics Dashboard

An author sees a private dashboard of aggregate statistics for each of
their works: views over time, reader drop-off by chapter, referral
sources (anonymized), geographic distribution (country-level, anonymized),
device breakdown, and reading completion rate.

**Privacy.** The dashboard is aggregate only. No individual reader is
identifiable. Geographic data is country-level, not city or region. Device
data is category (desktop, mobile, e-reader), not individual user-agent
strings. A work with fewer than 10 views suppresses all breakdowns except
the total view count, to prevent identification of individual readers.

**Referral.** Referral sources are categorized: Darkhold search, Darkhold
recommendation, external link (Discord, Tumblr, Twitter, direct), and
quote card. The author sees counts per category, not individual referring
URLs.

**Drop-off.** The drop-off chart shows the percentage of readers who
started each chapter. A chapter with a sharp drop-off is highlighted.
This is informational; the author decides what to do with it.

**Acceptance.**
- An author sees view counts for each of their works.
- A work with fewer than 10 views suppresses all breakdowns except total
  views.
- Referral sources are categorized, not individually identified.
- The drop-off chart shows per-chapter retention.
- No individual reader is identifiable in any dashboard view.

## 36.13 SEO Optimization

Every public page — work, chapter, author, collection, fandom, forum
topic — emits structured data (JSON-LD) using schema.org vocabulary:
`CreativeWork`, `Person`, `Review`, and `DiscussionForumPosting` as
appropriate. Sitemaps are generated with priority weighting: work pages
higher than tag pages, author pages higher than instance pages.

**Open Graph.** Every public page emits Open Graph and Twitter Card meta
tags. A work page uses the work's cover image (§31) or an auto-generated
card with the work title and tags. A quote card (§36.1) is a variant of
this.

**Canonical URLs.** Every page has a canonical URL. A work reachable by
multiple paths (by ID, by slug, by old slug) has one canonical URL; the
others redirect or rel-canonical to it. Hreflang tags are emitted for
translated works (§22).

**Server-side rendering.** Public pages are server-rendered and readable
without JavaScript. A search engine's crawler sees the same content as a
reader with JavaScript disabled. Interactive features (reactions, voting)
require JavaScript; the content does not.

**Acceptance.**
- A work page emits JSON-LD `CreativeWork` structured data.
- A work page's Open Graph image is the cover or a generated card.
- A page reachable by multiple paths has one canonical URL.
- A public page's core content is readable without JavaScript.
- A sitemap is generated and includes all public works and authors.

## 36.14 User-Facing Webhooks and CLI

A developer or power user may configure webhooks for events on their
pseud or works: new work published, new chapter, kudos received, new
follower, new forum post in a subscribed topic, achievement unlocked. A
webhook is a URL, a set of subscribed events, and a secret for HMAC
verification. Events are delivered as JSON payloads with idempotency keys.

**CLI client.** A command-line client (`darkhold-cli`) exposes the public
API (§23.1) as subcommands: `search`, `read`, `publish`, `import`, `stats`,
`sprint`. The client is a single binary, reads credentials from the system
keychain or a config file, and outputs JSON by default with optional human
readable formatting. Tab completion is provided for shells.

**Bot compatibility.** Discord bots, Telegram bots, Mastodon bots, and
Bluesky feed generators are thin REST clients of the public API (§23.1,
§23.2). No special bot endpoint exists; the public API is the bot
interface. The quote-card endpoint (§36.1) is one of the endpoints bots
call.

**Acceptance.**
- A user can configure a webhook for "new follower" events.
- A webhook delivery includes an HMAC signature and an idempotency key.
- A webhook that fails is retried with exponential backoff.
- The CLI client can search, read, and publish.
- A Discord bot posting a new work is a thin client of the public API.

## 36.15 Instance Discovery and Account Migration

A reader may discover other Darkhold instances and migrate their account
between instances. The instance directory is a public listing of Darkhold
instances that opt in to discovery, with stats (works, active users,
uptime, moderation style, federation scope).

**Directory.** Each instance in the directory lists: the instance name,
a short description, the primary fandoms (if any), the moderation style
(general, fandom-specific, NSFW, SFW), the federation scope (open, local,
unlisted), and live stats (works, active users, uptime). An instance opts
in by publishing a discovery record; the record is signed with the
instance's ActivityPub key.

**Discovery.** A reader may search the directory by fandom, language, or
moderation style. A "Find your community" wizard asks the reader about
their interests and recommends instances. The reader may view an instance's
directory entry and, with one click, begin account creation there.

**Migration.** A reader may migrate their account from one instance to
another. Migration exports the reader's works, bookmarks, reading
history, follows, achievements, and pseud identity, and imports them
on the destination instance. The destination instance creates the account,
imports the data, and redirects followers. The source instance marks the
account as migrated and stops serving it. Migration is a background job
with progress reporting.

**ActivityPub.** A migrated account is announced via ActivityPub. Followers
on other instances are notified of the new location. The old actor ID
resolves to a tombstone with a `movedTo` reference (ActivityPub
`Move` activity).

**Acceptance.**
- An instance can publish a discovery record.
- A reader can search the directory by fandom.
- A reader can migrate their account to another instance.
- After migration, the source account is a tombstone with a `movedTo`
  reference.
- Followers are notified of the migration.

## 36.16 Acceptance

- A quote card generated by an anonymous reader contains the selected
  text, work title, and author pseud.
- An AO3 profile URL with 50 works imports all 50; a mirror-mode import
  never alters the source.
- A reader who read at least one work in the prior year has a non-empty
  wrapped page.
- The daily prompt is the highest-voted unused prompt in the prior 24h.
- A gift exchange matching is deterministic; a participant with a DNW is
  never assigned a recipient requiring that DNW.
- A beta reader can claim an open request; annotations are private to the
  author and the assigned reader.
- A recommendation request surfaces auto-generated, machine-labeled
  suggestions.
- Fan art is invisible until the author approves it.
- An interactive work's reader can navigate branches and revisit chapters.
- A mood journal is private to the reader's pseud.
- A work with fewer than 10 views suppresses all breakdowns except total
  views.
- A work page emits JSON-LD structured data; public pages are readable
  without JavaScript.
- A webhook delivery includes an HMAC signature and an idempotency key.
- A migrated account's source is a tombstone with a `movedTo` reference.

## 36.17 What this section deliberately does not do

- **No paywalled growth.** Import from AO3, FFN, and Wattpad is a reader's
  right, not a paid feature. Cross-posting is free.
- **No ranking by popularity.** Recommendation threads surface responses by
  vote quality (§35.2), not by raw count. Gift exchanges match by
  preference, not by follower count.
- **No surveillance analytics.** Author analytics are aggregate and
  anonymized; no individual reader is identifiable.
- **No AI-generated content.** Auto-recommendations and auto-summaries
  (§35.5) are labeled and abstain when confidence is low. A mood-based
  recommendation draws from existing works, not generated text.
- **No lock-in.** Account migration means a reader who chose a small
  instance can move to a larger one without losing anything. The
  directory means a reader can choose again.

---

# 37. Multi-Platform Companion Bot

> **2026-09-20 addition.** Darkhold's companion bot is a thin client of
> the public API (§23.1) that lets readers search, browse, download, and
> interact with works from Discord, Telegram, Matrix, IRC, the Fediverse
> (Mastodon, Bluesky), and the terminal. The bot never touches the
> database; it speaks the same REST API as every other client.

## 37.0 Architecture

The bot is a **separate workspace** (`darkhold-bot`) with a platform-neutral
core driving thin adapters:

```
darkhold-bot/
├── crates/
│   ├── bot-core/          # typed API client, PlatformMessage IR, dispatch, intent, store, cache
│   ├── darkhold-bot-discord/     # Poise + Serenity adapter
│   ├── darkhold-bot-telegram/    # Teloxide adapter
│   ├── darkhold-bot-matrix/      # matrix-sdk adapter
│   ├── darkhold-bot-irc/         # irc crate adapter
│   ├── darkhold-bot-fediverse/   # Mastodon + Bluesky (raw XRPC)
│   └── darkhold-bot-cli/         # REPL + TUI (ratatui) + download tool
```

**Platform-neutral core.** `bot-core` exports:
- `DarkholdClient` — typed HTTP client for every public API endpoint
- `PlatformMessage` — intermediate representation with `RichItem` + `ActionRow`
- `do_*` functions — one implementation of each command (search, recs, download, ...)
- `intent` — free-form mention classification (optional LLM, heuristic fallback)
- `store` — token store (`/link` flow) keyed by platform user id
- `cache` — Redis pagination + response cache
- `ratelimit` — cross-platform rate limiter

**Adapters.** Each adapter renders `PlatformMessage` natively and wires
platform events to the shared `do_*` functions. No adapter contains
business logic.

**Why a separate workspace.** The bot brings its own dependencies (Poise,
Teloxide, matrix-sdk, irc, ratatui) that Darkhold's server does not need.
Deploying it independently means a bot restart does not restart the server.

## 37.1 Shared Infrastructure

**API client.** `DarkholdClient` wraps `reqwest::Client` and exposes one
method per public endpoint (§23.1): `search`, `recommendations`, `work`,
`work_download`, `work_bookmark`, `work_kudos`, `forum_categories`,
`forum_topics`, `forum_topic`, `forum_post_create`, `fandoms`, `fandom`,
`tags`, `random`, `trending`, `similar`, `also_bookmarked`, `blind_date`,
`comments`, `reading_status`, `user`, `user_works`, `user_bookmarks`,
`notifications`, `me`, `link_token`, `link`, `unlink`. Every method returns
a typed model; errors are `BotError`.

**Token store.** OAuth-style link flow: a reader runs `/link`, the bot
stores a pending code, the reader authorizes on the Darkhold site, the bot
exchanges the code for a token. Tokens are stored in Redis keyed by
`bot:{platform}:{user_id}`. The store also holds per-user preferences
(filter chips, recs tuners, track state).

**Pagination cache.** Search and list responses are cached in Redis with a
short TTL. A pagination session pointer (`bot:page:{user_id}`) tracks the
current page so `next`/`prev` work without re-fetching.

**Rate limiting.** Cross-platform rate limiter using Redis buckets. A user
who spams commands across Discord and Telegram shares one bucket. Limits
are configurable per-platform.

**Intent classification.** When a user @mentions the bot with free text
(not a slash command), `intent::classify` parses it. With
`LOHAVEN_BOT_LLM_ENABLED=0` (default), a heuristic parser handles URLs,
questions, and keywords. With the flag on, a local LLM (Ollama) classifies
against a fixed `Intent` enum — prompt injection can only pick from the
closed action set.

## 37.2 Commands

Every adapter exposes the same command surface. The canonical command list:

| Command | Description | Auth |
|---------|-------------|------|
| `/search <query>` | Search works with optional filters | no |
| `/ask <question>` | Natural-language archive question | no |
| `/recs` | Personalized recommendations | yes |
| `/fresh` | Recently active works | no |
| `/gems` | Hidden-gem recommendations | no |
| `/roll` | Random work from recs | yes |
| `/download <url>` | Download links (EPUB/PDF/MOBI) | no |
| `/metadata <url>` | Metadata card for a URL | no |
| `/bookmark <url>` | Bookmark a work | yes |
| `/kudos <url>` | Leave kudos | yes |
| `/work <id>` | Work detail card | no |
| `/fandoms` | List all fandoms | no |
| `/fandom <slug>` | Fandom detail | no |
| `/forum cats` | Forum categories | no |
| `/forum topics <slug>` | Topics in a category | no |
| `/forum show <id>` | Thread detail | no |
| `/forum reply <id> <text>` | Reply to a topic | yes |
| `/forum follow <id>` | Subscribe to a topic | yes |
| `/forum mark-read <id>` | Mark topic read | yes |
| `/forum search <query>` | Forum full-text search | no |
| `/blind-date` | Random work, hidden metadata | no |
| `/trending` | Trending works | no |
| `/similar <id>` | Similar works | no |
| `/also-bookmarked <id>` | Readers also bookmarked | no |
| `/comments <url>` | Work comments | no |
| `/random` | Random work | no |
| `/help [topic]` | Help text | no |
| `/link` | Link Darkhold account | no |
| `/unlink` | Unlink account | yes |
| `/me` | Linked account info | yes |

## 37.3 Discord Adapter

Built on Poise + Serenity. Slash commands with autocomplete for fandoms and
tags. Embeds for search results, metadata, and recommendations. Buttons
for pagination (`next`/`prev`) and actions (`download`, `bookmark`,
`kudos`). Free-form @mentions trigger intent classification.

**Guild configuration.** Server admins set default fandom filters, NSFW
channel restrictions, and command permissions via `/guild config`.

**OAuth.** `/link` generates a one-time code; the user authorizes on the
Darkhold site; the bot stores the token.

## 37.4 Telegram Adapter

Built on Teloxide. Slash commands with the same surface as Discord.
Inline mode: type `@darkholdbot <query>` in any chat for instant results.
Callback buttons for pagination and actions. Channel integration: admins
point a channel at a fandom or author feed for auto-posts.

**Instant View.** Works shared via the bot use Telegram's Instant View
renderer when available.

## 37.5 Matrix Adapter

Built on matrix-sdk. Logs into a homeserver, joins configured rooms, listens
for room messages. Renders `PlatformMessage` as HTML `m.room.message`.
Supports both slash commands and free-form @mentions.

## 37.6 IRC Adapter

Built on the `irc` crate. Connects to an IRC server, joins channels,
responds to `!command` prefix and free-form text. Renders as plain text
with numbered actions (IRC has no buttons).

## 37.7 Fediverse Adapter

**Mastodon.** Polls `/api/v1/notifications` for mentions. Replies to
mentions with rendered `PlatformMessage`. Posts new works to a configured
Mastodon account (one per work, with tags and quote card image). Supports
Misskey, Akkoma, Pleroma, GoToSocial via the same Mastodon-compatible API.

**Bluesky.** Polls `app.bsky.notification.listNotifications` via raw XRPC
(no atrium dependency). Replies are posted with
`com.atproto.repo.createRecord` on `app.bsky.feed.post`, threading into
the original post. Files are not supported from a bot app-password;
`PlatformMessage::File` degrades to the download link.

**Piefed/Lemmy.** Poll-based community monitor using the Lemmy API. Posts
new works matching configured filters to a community.

## 37.8 CLI/TUI Adapter

**REPL.** `darkhold-bot repl` runs a read-evaluate-print loop. Line grammar:
- `quit`/`exit` — end session
- `!cmd args` — command dispatch
- `page N`/`next`/`prev`/`first`/`last` — paginate last list
- bare fanfic URL — metadata card
- `1`..`9` — pick numbered action from last reply
- any other text — intent classification

**TUI.** `darkhold-bot tui` runs a three-pane terminal UI (ratatui):
left pane with Search/Forum tabs, right pane with metadata or threads,
bottom status bar + input line. Keybindings: `↑/↓` move cursor, `Enter`
open, `Tab` switch pane, `h/l` switch tab, `/` focus input, `q` quit,
`r` refresh, `d` download, `b` bookmark, `f` follow, `R` reply.

**Download tool.** `darkhold-bot download <url>` fetches a work in the
specified format and writes it to disk. Pipe-friendly: `darkhold-bot
search --json | jq '.results[0].url' | darkhold-bot download --format epub`.

## 37.9 Webhooks

The bot can receive webhooks from Darkhold (§36.14) and forward them to
configured platform channels. A new-work event in a fandom can be posted
to a Discord channel, a Telegram group, a Matrix room, or an IRC channel.

## 37.10 Configuration

Environment variables (all prefixed `LOHAVEN_BOT_`):

| Variable | Default | Description |
|----------|---------|-------------|
| `LOHAVEN_BOT_API_URL` | `https://darkhold.polarisocial.xyz` | Darkhold instance URL |
| `LOHAVEN_BOT_REDIS_URL` | `redis://127.0.0.1:6379` | Redis connection |
| `LOHAVEN_BOT_DISCORD_TOKEN` | — | Discord bot token |
| `LOHAVEN_BOT_TELEGRAM_TOKEN` | — | Telegram bot token |
| `LOHAVEN_BOT_MATRIX_HOMESERVER` | — | Matrix homeserver URL |
| `LOHAVEN_BOT_MATRIX_USER` | — | Matrix user ID |
| `LOHAVEN_BOT_MATRIX_PASSWORD` | — | Matrix password |
| `LOHAVEN_BOT_IRC_SERVER` | — | IRC server host |
| `LOHAVEN_BOT_IRC_NICK` | `darkhold-bot` | IRC nick |
| `LOHAVEN_BOT_MASTODON_INSTANCE` | — | Mastodon instance |
| `LOHAVEN_BOT_MASTODON_TOKEN` | — | Mastodon access token |
| `LOHAVEN_BOT_BSKY_HANDLE` | — | Bluesky handle |
| `LOHAVEN_BOT_BSKY_PASSWORD` | — | Bluesky app password |
| `LOHAVEN_BOT_LLM_ENABLED` | `0` | Enable Ollama intent classification |
| `LOHAVEN_BOT_LLM_URL` | `http://localhost:11434` | Ollama URL |
| `LOHAVEN_BOT_LLM_MODEL` | `llama3.2` | Ollama model |
| `LOHAVEN_BOT_RATE_LIMIT_PER_MINUTE` | `10` | Commands per user per minute |
| `LOHAVEN_BOT_CACHE_TTL` | `300` | Response cache TTL (seconds) |

## 37.11 Acceptance

- A user can search Darkhold from Discord, Telegram, Matrix, IRC, and the terminal.
- A user can link their Darkhold account via `/link` and use authed commands.
- A user who @mentions the bot with a fanfic URL gets a metadata card.
- A user who @mentions the bot with a natural-language question gets an answer.
- Pagination (`next`/`prev`) works across all adapters.
- A Mastodon mention of the bot triggers a reply with search results.
- A Bluesky mention of the bot triggers a reply with search results.
- The TUI runs in a terminal and renders search results, metadata, and forum threads.
- The CLI download tool fetches a work in the specified format.
- A webhook from Darkhold is forwarded to a configured Discord channel.
- A user who sends 11 commands in a minute is rate-limited on the 11th.
- The bot shares one rate limit bucket across Discord and Telegram for the same user.

## 37.12 What this section deliberately does not do

- **No server coupling.** The bot is a separate workspace with its own
  dependencies. It talks to Darkhold's public API, not its database.
- **No AI-generated content.** Intent classification is optional and
  heuristic by default. The LLM can only pick from a closed action set.
- **No paywalled features.** Every command available in the bot is also
  available in the web interface. The bot is a convenience, not a premium
  tier.
- **No platform lock-in.** A reader who uses the bot on Discord can switch
  to Telegram without losing their linked account or preferences.


---

# 38. Instance Configuration — The Self-Hosted Contract

> **2026-09-20 addition.** Darkhold is self-hosted. The operator — not the
> codebase — decides how their instance behaves. This section codifies that
> principle: every tunable value is admin-configurable via `darkhold.toml`,
> with sensible defaults that let a fresh instance run without touching a
> single config line.

## 38.1 The principle

1. **No hardcoded magic numbers.** If a value affects behavior (timeouts,
   limits, thresholds, retention windows, budgets, taxonomies), it lives in
   `Config`, not a `const` in application code.
2. **Defaults are safe, not restrictive.** A fresh `darkhold.toml` with
   every section omitted must produce a working instance. Defaults favor
   development-friendliness; production hardening is opt-in.
3. **Every config key has a documented default.** The operator can see what
   the default is without reading source code.
4. **Validation at startup, not at use.** A malformed config key refuses to
   start with a clear error message. No silent fallbacks to arbitrary values.
5. **Environment overrides file.** `DARKHOLD_*` environment variables take
   precedence over the file, so containerized deployments can inject secrets
   and tune values without rewriting the file.

## 38.2 Currently configurable (verified against `Config`)

| Section | Key | Default | Purpose |
|---------|-----|---------|---------|
| `[site]` | `name` | `"Darkhold"` | Instance display name |
| `[site]` | `base_url` | auto from bind+port | Canonical URL |
| `[site]` | `contact_email` | `None` | Admin contact |
| `[site]` | `topics` | `[]` | Public discovery topics |
| `[server]` | `bind` | `"127.0.0.1"` | Listen address |
| `[server]` | `port` | `8080` | Listen port |
| `[server]` | `max_body_bytes` | `2097152` (2 MiB) | Max request body |
| `[server]` | `request_timeout_secs` | `30` | Request timeout |
| `[database]` | `url` | `sqlite://./data/darkhold.sqlite` | DB connection string |
| `[database]` | `max_connections` | `5` (dev) / `10` (prod) | Connection pool size |
| `[database]` | `acquire_timeout_secs` | `10` | Pool acquire timeout |
| `[storage]` | `root` | `"./data"` (dev) / `"/var/lib/darkhold"` (prod) | Blob storage root |
| `[security]` | `cookie_secure` | `false` (dev) / `true` (prod) | Secure cookie flag |
| `[security]` | `session_ttl_days` | `30` | Session lifetime |
| `[security]` | `csrf_required` | `true` | CSRF protection |
| `[security]` | `trust_proxy` | `false` | Trust `X-Forwarded-*` |
| `[logging]` | `filter` | `"info,darkhold_app=debug"` | Log filter |
| `[logging]` | `format` | `"pretty"` (dev) / `"json"` (prod) | Log format |
| `[accounts]` | `registration_open` | `true` | Allow new registrations |
| `[age]` | `threshold` | `14` | Age of consent threshold |
| `[age]` | `guardian_workflow_enabled` | `false` | Guardian authorization |
| `[rate_limits]` | `auth.burst`, `auth.per_minute` | `5`, `20` | Auth rate limit |
| `[rate_limits]` | `write.burst`, `write.per_minute` | `10`, `60` | Write rate limit |
| `[rate_limits]` | `search.burst`, `search.per_minute` | `20`, `120` | Search rate limit |
| `[rate_limits]` | `export.burst`, `export.per_minute` | `3`, `10` | Export rate limit |
| `[rate_limits]` | `default.burst`, `default.per_minute` | `30`, `180` | Default rate limit |
| `[imports]` | `solver_url` | `None` | CAPTCHA solver URL |
| `[imports]` | `archive_fallback` | `false` | Fallback to archive.org |
| `[imports]` | `honour_robots` | `true` | Respect robots.txt |
| `[theme]` | `mode` | `"thematic"` | Theme mode: `generic`, `thematic`, `adaptive` (§0.4.6) |
| `[theme]` | `allow_user_opt_out` | `true` | Whether the §16.5 dial can reach zero for theme influence |
| `[theme]` | `theme_dial_floor_bp` | `1000` | Dial lower bound (basis points) when opt-out is locked |
| `[theme]` | `adaptive_max_drift_bp` | `0` | Maximum adaptive drift in basis points (0 = no drift) |
| `[theme]` | `influence_sources` | `[{ kind = "operator_topics" }]` | Ordered influence sources (§0.4.6) |
| `[theme]` | `boost_tags` | `[]` | Tag substrings that boost discovery rank |
| `[theme]` | `suppress_tags` | `[]` | Tag substrings that suppress discovery rank |
| `[theme]` | `tag_gravity_bp` | `{}` | Per-tag gravity in basis points (overrides boost/suppress) |
| `[tts]` | `engine` | `"piper"` | TTS engine (`silent` for a pipeline check without a synthesizer) |
| `[tts]` | `piper_path` | `None` | Piper binary path |
| `[tts]` | `piper_voice_model` | `None` | Piper voice model |
| `[tts]` | `default_voice` | `None` | Default voice |
| `[tts]` | `monthly_spend_cap_cents` | `None` | Monthly TTS spend cap |
| `[directory]` | `page_size` | `50` | Entries per page |
| `[directory]` | `require_approval` | `true` | Submissions need operator approval before becoming visible |
| `[directory]` | `extra_categories` | `[]` | Operator-added categories beyond the seeded eight |
| `[directory]` | `vote_weighting` | `"trust_and_taste"` | `flat`, `trust`, or `trust_and_taste` |
| `[directory]` | `trust_vote_weights` | `"0.5,0.75,1.0,1.25,1.5,1.75,2.0"` | Multiplier per trust level TL0–TL6 |
| `[directory]` | `taste_vote_floor` | `0.75` | Vote multiplier at taste affinity 0 |
| `[directory]` | `taste_vote_ceiling` | `1.25` | Vote multiplier at taste affinity 1 |
| `[forum]` | `vote_budget` | `[(1,10),(3,30),(5,60)]` | Vote budget per TL |
| `[forum]` | `karma_decay_percent` | `5` | Monthly karma decay % |
| `[forum]` | `meta_mod_points` | `1` | Points per meta-mod verdict |
| `[forum]` | `meta_mod_min_verdicts` | `3` | Min verdicts to elect moderator |
| `[forum]` | `min_vote_weight_bp` | `100` | Min vote weight in basis points |
| `[forum]` | `work_discussion_default` | `"thread_only"` | Default discussion mode |
| `[browse]` | `default_sort` | `"for-you"` | Ordering for a signed-in reader with a profile (§43.4) |
| `[browse]` | `anonymous_sort` | `"top"` | Neutral ordering for anonymous traffic (§43.4) |
| `[browse]` | `surface_defaults` | unset | Per-surface overrides of `default_sort` |
| `[weighting]` | `mode` | `"trust_taste_contribution"` | `flat \| trust \| trust_taste \| trust_taste_contribution` (§16.16) |
| `[weighting]` | `taste_floor` | `0.75` | Taste multiplier floor; `taste_floor × taste_ceiling ≤ 1.0` enforced |
| `[weighting]` | `taste_ceiling` | `1.25` | Taste multiplier ceiling |
| `[weighting]` | `contribution_floor` | `1.0` | Contribution multiplier floor |
| `[weighting]` | `contribution_ceiling` | `2.0` | Contribution multiplier ceiling |
| `[weighting]` | `contribution_window_days` | `180` | How far back contribution is counted |
| `[weighting]` | `demand_diversity_percent` | `20` | Fraction of surfaced demand with no boost; must be `> 0` |
| `[discovery]` | `taste_sources` | `[{ kind = "admin" }]` | Taste sources and their members (§16.15) |
| `[discovery]` | `taste_source_min_members` | `5` | Cohort-size floor enforced at startup |

## 38.3 Hardcoded values that MUST become configurable

These are currently `const` values in application code. They must be moved to
`Config` with defaults and TOML keys.

| Current location | Constant | Proposed key | Default |
|------------------|----------|--------------|---------|
| `crates/app/src/exports.rs` | `RETENTION_DAYS = 7` | `[exports] retention_days` | `0` (forever) |
| `crates/app/src/exports.rs` | `GRANT_TTL_SECONDS = 3600` | `[exports] grant_ttl_secs` | `3600` |
| `crates/app/src/revisions.rs` | `REVISION_TTL_SECONDS = 604800` | `[revisions] ttl_secs` | `604800` |
| `crates/app/src/worker.rs` | `TERMINAL_JOB_RETENTION = 30d` | `[jobs] terminal_retention_days` | `30` |
| `crates/app/src/bulk_export.rs` | `DEFAULT_MAX_ITEMS = 50` | `[bulk_export] max_items` | `50` |
| `crates/app/src/bulk_export.rs` | `DEFAULT_MAX_BYTES = 1GiB` | `[bulk_export] max_bytes` | `1073741824` |
| `crates/domain/src/library.rs` | `UPDATE_CHECK_RETENTION_DAYS = 90` | `[library] update_check_retention_days` | `90` |
| `crates/app/src/library_updates.rs` | `CHECK_BATCH = 50` | `[library] check_batch` | `50` |
| `crates/app/src/administration.rs` | `webhook_timeout_secs = 10` | `[administration] webhook_timeout_secs` | `10` |
| `crates/app/src/administration.rs` | `webhook_max_attempts = 5` | `[administration] webhook_max_attempts` | `5` |
| `crates/app/src/administration.rs` | `webhook_base_delay_ms = 500` | `[administration] webhook_base_delay_ms` | `500` |

## 38.4 Migration path

1. Add new fields to the relevant `*Config` struct with `serde::Deserialize`.
2. Add defaults to `*Config::default()`.
3. Read values in `Config::load()` from the TOML file.
4. Replace `const` references with `config.xxx` calls.
5. Update `docs/spec.md` §38.2 and §38.3.
6. Update `docs/config-reference.md` (create if missing).

## 38.5 Acceptance

- Every hardcoded value in §38.3 has a corresponding `[section] key` in
  `darkhold.toml`.
- `darkhold.toml` with all defaults omitted produces a working instance.
- Setting `retention_days = 0` disables export cleanup entirely.
- A malformed config value (e.g., `retention_days = -1`) refuses to start
  with a clear error.
- All existing tests pass with default config values.

## 38.6 What this section deliberately does not do

- **No runtime reload.** Config changes require a restart. (Future: SIGHUP
  reload, but not now.)
- **No per-user overrides.** Instance config is global. User preferences are
  in `privacy_settings` and `reader_settings`, and in the other per-domain
  settings tables (§46.3) — user configuration lives in the database, never
  in the config file.
- **No feature flags.** This is about tuning values, not toggling features.
  Feature gating is done at compile time or via Cargo features.

## 38.7 `doctor` — make the existing command honest

> **2026-09-30 addition.** §38 makes the instance configurable; nothing made it
> *checkable*, and `crates/app/src/doctor.rs` already answers half of that. This
> section is therefore a **delta on shipped code**, not a new command. Every
> defect below was verified by reading the source, not inferred from the spec.

`doctor` already runs 18 checks across `config-file`, `migrations`,
`database-file`, `storage`, `disk-space`, `narration` and `assets`, and already
prints a `fix:` remedy line naming the setting to change on each failure. That
is the hard part and it exists. Three things do not, and each is a specific
omission rather than a missing feature:

**38.7.1 `--strict` is declared, accepted, and ignored.** `DoctorArgs.strict`
(`crates/app/src/cli.rs:204`) is documented as "treat warnings as failures", but
`doctor::run` binds it as `_args` (`crates/app/src/doctor.rs:88`) and never
reads it. An operator who passes `--strict` gets a zero exit code and a
`0 failing, 3 warning(s)` line. **A flag that does nothing is worse than an
absent flag**, because it converts a warning the operator asked to be treated as
fatal into a green run. `strict` must make `Severity::Warning` count as a
failure, and a test must assert the exit code differs between `strict: false`
and `strict: true` on a report that has warnings and no failures — otherwise the
parameter can be dropped again with the suite green.

**38.7.2 There is no skip state, so a check that could not run reads as a
check that ran.** `Report.checks` holds `Severity::{Ok, Warning, Fatal}` and
nothing else; `grep -rn 'skip' crates/app/src/doctor.rs` returns **zero**. A
check whose precondition is absent — a federation peer configured but
unreachable, a search index backend not compiled in, the dual-engine Postgres
arm when `DARKHOLD_TEST_PG_URL` is unset — is either omitted from the report
or reported as `ok`, and both readings tell the operator the instance was
examined. Add `Severity::Skipped` with a **mandatory reason string**; a bare
skip is a defect, and `render` must print it as its own line, never as a
warning. This is the same class as `docs/verification.md`'s rule that a partial
run be reported as partial, and as Trap 1 in this project's own goal doc (nine
e2e tests reporting `passed` having executed nothing).

**38.7.3 The report ends with a count and nothing else.** `render` finishes
with `"{n} check(s): {failures} failing, {warnings} warning(s)"`. **It does not
state what it did not check.** A diagnostic that overstates its coverage
converts "I have not looked" into "I have looked and it is fine", and the reader
of that line is the operator deciding whether to trust a production instance.
The report ends with an explicit **NOT CHECKED** block naming each omitted area
and why (backup restore needs a target host; worker network egress and TLS
termination are not observable from the box; any check skipped per §38.7.2).
Borrowed from GRAVITY SPEC §31.2, whose honesty clause is the half worth
copying.

**38.7.4 Never reachable over HTTP.** Unchanged and already true: `doctor` is a
CLI command with no route. §24.2's public statistics remain the reader-facing
surface and must not grow an operator mode — a diagnostic endpoint is a map of
an instance's internals, including which settings are unusual.

**38.7.5 Acceptance.**
- `--strict` on a report with warnings and no failures exits non-zero; without
  it, zero. One test, both branches. (Control: the test fails if `strict` is
  ignored again — which is the current state.)
- A check whose precondition is absent reports `Skipped` **with** a reason, and
  the rendered output contains that reason verbatim. Removing the reason string
  from the type must fail the test.
- The rendered report's final block is `NOT CHECKED` and is non-empty on a run
  where nothing was skipped, because the areas §38.7.3 lists are unobservable
  from the box on **every** run — an empty NOT CHECKED block would itself be the
  overstatement this clause forbids.
- Every check reporting `Ok` executed its probe. The snapshot check is the one
  to pin: it must decrypt-and-restore rather than read a manifest, because
  Trap 3 shipped an entire unmasked instance while every gate was green.

# 39. Resource Directory — a community-curated map of the fandom ecosystem

> **2026-09-21 addition.** Darkhold is one node in a fandom ecosystem that
> spans archives, Discord servers, author platforms, writing tools and
> communities. Readers arriving at a fresh instance have no map of that
> ecosystem; this section gives them one, ranked by the people who use it.
> The design borrows the shape of a well-known "list-of-sites" directory:
> many categories, one ranked list per category, ranked by users — but every
> ranking input is a named community vote, never traffic, never money, and
> never the administrator's private taste (§0.3).

## 39.1 Scope — lists and their entries

The surface is a set of **curated lists**. A list is a ranked collection of
**entries**, and an entry is one of two kinds:

- **External resources** — things that do not live on this instance: fanfiction
  archives, Discord servers, author platforms and homepages, writing tools,
  communities (subreddits, Tumblr tags, forums), podcasts and newsletters, and
  other Darkhold instances (which also appear in the §36.15 instance
  directory; a list entry links to that record rather than duplicating its
  stats).
- **Internal references** — works, authors (pseuds), tags and fandoms **on this
  instance**. An internal entry stores the referenced id, not a copy: a work
  entry renders from the live work row, so a list never goes stale and never
  widens what the reference alone may show (an ineligible work is refused at
  submission, and an entry whose work later becomes private is hidden from
  everyone but its curator until it is public again).

Every list has a **kind** — `external`, `works`, `authors`, `mixed` — and the
kind gates what an entry may reference: a `works` list accepts only work ids,
an `authors` list only pseud ids, `mixed` and `external` accept any external
resource (internal references only in `mixed`). Categories from §39.2 apply
to external entries inside any list.

**Instance lists.** Any list may be marked by the operator as an **instance
list** — the curated face of this instance, shown on the landing page and in
the site header ("Start here", "This month's picks", "The archives we read").
Instance lists are the operator's editorial surface: the operator picks which
lists represent the instance and in what order; the ranking inside each list
is still the community's votes (§39.4). An instance list is read-only to
everyone but its curator and the operator.

## 39.2 The surface

`/directory` with:

- **Category tabs**, one ranked list per category, ordered by score
  descending, ties broken by submission date (older first).
- **Entry cards**: title (linked), one-line description, tags, score, vote
  controls, submitter handle, submission date. An entry the viewer has already
  voted on shows its state.
- **Search** across title, description and tags, per category or global.
- **Tag filter**: clicking a tag narrows the list to entries carrying it.
- **Pagination** with a page size set by `[directory].page_size` (default 50).

Categories are seeded (`fanfiction_archive`, `discord_server`,
`author_platform`, `writing_tool`, `community`, `podcast_newsletter`,
`darkhold_instance`, `other`) and the operator may add more through
`[directory].extra_categories` — the self-hosted contract (§38) applies: the
category list is instance configuration, not code.

## 39.3 Submission and review

Any signed-in account may submit an entry: category, title, URL, description
(≤ 500 characters), optional tags. The URL must be absolute http(s) and must
not resolve to a private or loopback address (the same SSRF rules the
§14.9 webhook verifier follows).

Review is operator-configurable:

- `[directory].require_approval = true` (default): a submission is **pending**
  and invisible to everyone except its submitter and the operator until the
  operator approves it. Approval is one click from the operator's queue and
  is recorded with approver and timestamp.
- `require_approval = false`: submissions are visible immediately. The
  operator may still remove an entry, and removal is recorded.

An entry may be edited by its submitter while pending; after approval, only
the operator may edit or remove. Removal never cascades to votes — a removed
entry's rows stay for audit and a resubmission of the same URL starts at
zero.

## 39.4 Voting and ranking

One vote per account per entry, `+1` or `-1`, toggleable (voting the same
value again removes the vote; voting the other value flips it). The score is
the sum of live weighted votes, denormalised onto the entry row and
recomputed inside the same transaction as the vote so the list never shows a
stale score.

**Vote weight.** A vote carries a weight — the directory is the instance's
curated front door, and whose recommendation counts more is operator policy:

```text
vote_weight = trust_multiplier(voter_trust_level)
            × taste_multiplier(voter_admin_taste_affinity)
```

- **Trust multiplier** scales with the §19.1 ladder. Defaults:
  TL0 0.5, TL1 0.75, TL2 1.0, TL3 1.25, TL4 1.5, TL5 1.75, TL6 2.0 —
  a reviewed trusted regular's recommendation counts for more than a
  day-old account's, and the operator can retune every rung through
  `[directory].trust_vote_weights` (seven comma-separated multipliers).
- **Taste multiplier** scales with the voter's affinity to the
  administrator's taste profile — the same `aggregate_affinities` signal the
  §9.7.4 demand multiplier uses, applied to a voter instead of a work.
  Affinity 0 maps to `[directory].taste_vote_floor` (default 0.75) and
  affinity 1 maps to `[directory].taste_vote_ceiling` (default 1.25).

Weighting is operator-configurable: `[directory].vote_weighting` is one of
`flat` (every vote weighs 1 — the weightless directory), `trust` (trust
multiplier only), `trust_and_taste` (both; the default). `flat` is always
available as the off switch.

**Silence is the contract (§0.3).** Weights are applied, never shown: no
voter list, no per-voter attribution, no weight breakdown, no user-facing
label that taste influenced anything. A reader sees a score; nothing about
the score reveals the administrator's taste profile or any individual's
affinity to it. The same rule ratings follow (§33.2) applies to the
individual vote; the same rule the demand multiplier follows (§9.7.4)
applies to the taste signal.

A vote on a directory entry is public in the aggregate (the score) and
private in the individual. Weight recomputation is triggered by trust-level
changes and nightly taste-refresh jobs, folded into the denormalised score
in the same transaction as the change.

## 39.5 Acceptance

- An anonymous reader sees only approved entries, ranked by score, and can
  search and filter by category and tag.
- A signed-in reader can submit an entry, and with `require_approval = true`
  sees their own pending entry with a visible "pending review" state.
- Voting twice with the same value removes the vote; voting the other value
  flips it; the score the list shows reflects the change immediately.
- With `vote_weighting = "trust_and_taste"`, a TL4 vote moves the score more
  than a TL0 vote on the same entry; with `vote_weighting = "flat"` they move
  it equally.
- No surface, API response or error message reveals a voter's weight, the
  taste component of any score, or the administrator's affinity to any
  voter.
- A URL that is not absolute http(s), or that points at a loopback or private
  address, is refused with a named reason.
- The operator's queue lists pending entries with submitter and date;
  approval makes the entry visible to everyone in the same request.
- A category added through `[directory].extra_categories` appears on the
  surface after a restart with no code change.

## 39.6 What this section deliberately does not do

- **No paid placement, no affiliate links, no sponsored entries.** Money
  never touches the directory (§0.3).
- **No weight disclosure.** Vote weights — trust or taste — are never
  surfaced, exported or explained per voter (§0.3).
- **No traffic or uptime probing.** The instance does not fetch listed URLs
  on a schedule; a dead link is reported by users, not detected by bots.
- **No federation of the directory itself.** Entries are local to this
  instance. Sharing curated lists between instances is a future concern and
  would ride §36.15's discovery records, not this table.
- **No per-entry comment threads.** The forum (§17) is where discussion
  belongs; an entry links out, it does not host.

---

# 40. Remix — fork with provenance, and permission statements made enforceable

> **2026-09-21 addition.** Spec §33.1 defined permission statements and
> derivative lineage as a draft. This section schedules their implementation
> and adds the one thing §33.1 described only as data: the *affordance*. A
> derivative edge nobody can create is a schema, not a feature.

## 40.1 The fork affordance

A **Fork this work** action on every eligible work page. One click creates a
new draft owned by the forker, linked to its parent through the §33.1
derivative lineage edge (`kind = remix` by default), inheriting the parent's
tags, fandoms, characters and relationships, and copying no body text — a
fork starts empty, because the forker's words are the point.

Guards, in order:

1. **Permission statement.** The parent's `remix` statement is checked: `no`
   refuses with the statement named in the refusal; `ask` routes to a
   request the author answers (never auto-approved); `unstated` and `yes`
   proceed. The refusal names the statement, per §33.1.
2. **Exclusion registry.** A parent on the exclusion registry is refused by
   name.
3. **Depth limit.** `[works].max_fork_depth` (default 3): a work whose
   lineage chain is already that deep refuses with the chain shown. Fork
   chains that go forever are how low-effort copies drown a platform.
4. **Visibility.** A fork of a private work is private; a fork never widens
   the parent's audience.

The parent's page lists its children under a **Remixes** heading, each with
its lineage kind and a link. The child's page names its parent the same way.
The edge survives orphaning (§32.3) and deleting a parent never deletes a
child.

## 40.2 Permission statements, implemented

The §33.1 statement model becomes real on every work: `podfic`,
`translation`, `remix`, `continuation`, `redistribution`, `ai_training` —
each `yes | ask | no | unstated`, defaulting to `unstated`, editable only by
the owner, surviving orphaning and account deletion. The work editor grows a
**Sharing & permissions** panel with one control per statement and a plain
sentence under each ("Readers may translate this work without asking" /
"Readers must ask first" / "Readers may not translate this work").

Enforcement doors, each naming the statement in its refusal:

- Fork (§40.1) checks `remix`.
- The translation pipeline (M17) checks `translation` before a request is
  created.
- Narration/TTS (M26) checks `podfic`.
- The import adapters (M6) carry a source-published statement through with
  provenance and never upgrade `unstated` to `yes`.

## 40.3 Acceptance

- The fork button on a work whose statement is `remix: no` refuses and names
  the statement; `ask` creates a request; `yes` and `unstated` create a
  draft.
- A fork inherits tags and lineage, copies no body text, and appears in its
  parent's Remixes list.
- A chain at `max_fork_depth` refuses with the chain shown.
- Every statement is editable by the owner only, and the editor shows the
  effective sentence for each.
- A statement change is recorded with its before and after values.

## 40.4 What this section deliberately does not do

- **No automatic enforcement of external platforms' rules.** The statement is
  the author's declaration; chasing violations off-instance is the author's
  choice, not the instance's job.
- **No licence generation.** The statement is not a legal licence (§32 owns
  rights); it is a machine-readable social contract.
- **No retroactivity.** Statements gate new derivatives; existing ones stand.

---

# 41. Longevity and ambient social signals

> **2026-09-21 addition.** Two Gravity-derived signals, adopted because they
> serve the priority stack's first item — maximise high-quality fiction —
> without optimising for engagement (§0.3's vital-sign rule).

## 41.1 Content half-life

A work's **half-life** is how long it keeps being read after publication.
Freshness (§16.14) biases recency; completion rates (§9.8) measure the first
read. Neither answers the question a reader actually asks: *is this still
worth reading now?* A work still being finished and discussed two years on
is evergreen quality — the thing the priority stack names first.

Computation, nightly, per work published more than `[discovery].half_life_min_age_days`
(default 30) days ago: from `reading_events`, the ratio of readers who
started the work in the last 30 days to those who started it in its first 30,
expressed in basis points (`half_life_bp`, `INTEGER`, house binding rules).
The score is written onto the work row by a scheduled job and is **never
shown to readers as a number** — it is a ranking input, consumed by the
discovery engines as a multiplier on `Candidate.score` (§16.3's blend), the
same silent-reordering contract operator affinity follows.

Configuration: `[discovery].enable_half_life` (default `false` until the job
proves itself), `half_life_min_age_days`, `half_life_window_days` (default 30).

## 41.2 Interaction tiers — ambient warmth

Most readers never comment (§17's positivity model shapes comments; it has
nothing for the silent majority). Interaction tiers give a shy reader a
graded way to matter: every interaction with an author's works — reading a
chapter, finishing a work, reacting, commenting — accumulates a private
**warmth** value between the reader's account and the author's. Warmth
crosses thresholds (`lurk < react < comment < create`, the thresholds in
basis points under `[community].warmth_thresholds`) and the resulting tier
is shown to the author as an aggregate only: "this month, 34 lurkers, 12
reactors, 4 commenters, 2 creators engaged with your works." Never a list of
names, never a per-reader value, never shown to the reader themselves — the
reader sees nothing, because a warmth meter on your own reading is a
streak-shaped dark pattern (§0.2 attention rules).

Recording hooks: `record_reading_progress`, quick reactions, comments. Each
hook writes one row (upsert by pair, accumulate the delta, recompute tier)
inside the same transaction as the interaction it accompanies.

## 41.3 Acceptance

- With `enable_half_life = true`, the nightly job writes `half_life_bp` on
  eligible works and a changed score reorders discovery output with no field
  changes (the §16.3 silent rule).
- A work with no recent readers has a lower half-life score than one still
  being finished; the job is idempotent — running twice changes nothing.
- An author's aggregate panel shows tier counts; a test asserts no endpoint
  exposes a per-reader warmth value or a reader list.
- Warmth accumulates across interactions within one transaction; a failed
  interaction writes no warmth.

## 41.4 What this section deliberately does not do

- **No public half-life badge.** The score is a ranking input, not a label;
  publishing it would make recency-of-attention a target.
- **No reader-facing warmth.** The reader never sees their own tier or
  progress toward one — the anti-streak rule is absolute.
- **No warmth in ranking.** Warmth describes a reader-author relationship;
  it never feeds discovery, search or any public ordering.


# 42. Export CTAs — instance-configurable, curator-marked

Exported ebook files carry a call-to-action (CTA) pointing readers back to
the instance: "read more at …", "leave a comment", "support the author".
CTAs are growth surface, and growth surface is exactly what must not be
forced on authors who already do their own outreach.

## 42.1 Placement

The CTA is appended after the last paragraph of a chapter's XHTML:

- **`per_chapter`** (default): every chapter ends with the CTA.
- **`per_work`**: only the final chapter carries the CTA.
- **`off`**: no CTA anywhere.

```toml
[exports]
cta_placement = "per_chapter"   # per_chapter | per_work | off
cta_html = "Read more at <a href=\"https://example.org\">Example</a>."
```

`cta_html` is an operator-authored XHTML fragment. It is sanitized with the
same allow-list as chapter bodies ([`crate::document`]) before it is
embedded — an operator's configure-file typo must not produce an invalid
EPUB, and a compromised config file must not smuggle script into readers'
devices.

## 42.2 The author-CTA exemption

A work whose author already includes their own CTA (in an author's note,
a bio block, a "support me" paragraph) must not receive the instance CTA:
doubling up is noise, and speaking over the author is the one thing this
platform does not do.

Whether a work carries its own CTA is **marked by curators** — accounts at
trust level ≥ 3 — through a quorum vote:

- `cta_marks(work_id, curator, has_own_cta, marked_at)` records each mark.
- A work is exempt when marks agreeing on `has_own_cta = true` reach
  **quorum** (default 2 agreeing marks, `[exports] cta_quorum = 2`).
- Marks are revocable; retracting a mark recomputes the exemption.
- The exemption is evaluated at export time, never cached in the work row:
  a curator's retraction takes effect on the next export.

## 42.3 Rules

- The exemption applies to the whole work, not per chapter.
- The CTA never renders inside the attribution block (§13.3) — attribution
  is legal notice, not growth surface.
- `validate()` reports `cta_chapters: Vec<u32>` so tests can assert exactly
  which chapters carry the CTA.
- If `cta_html` is unset, the default is a plain link to the instance's
  base URL.

## 42.4 Acceptance

- Default config exports a work with `per_chapter` CTAs on every chapter.
- `per_work` places the CTA on the final chapter only; `off` places none.
- A work with quorum-marked `has_own_cta` exports with no CTA in any
  placement mode.
- A single curator's mark without quorum does not suppress the CTA.
- Retracting marks below quorum restores the CTA.
- Malformed `cta_html` (e.g. `<script>`) is sanitized or refused, never
  embedded raw.
- The CTA does not appear in the attribution section of any export.

---

# 43. Recommendation-first browsing — one ordering contract for every surface

> **2026-09-21 addition.** §16 defines the engines, §16.5 promises the reader's dial applies to
> "all surfaces", and §16's acceptance says exact and chronological sorts stay exact — but no
> section ever named the surfaces or defined how a browse page chooses an order. In practice each
> route author chose, and this section says otherwise: a reader who has told the instance what they
> like gets that taken into account *wherever they browse*, and every other ordering remains one tap
> away. This section is the contract; §16 is the mechanism.

## 43.1 Surfaces

Every one of these takes the §43.2 vocabulary, and each has a configured default:

`/discover`, `/fandoms/:id`, `/tags/:tag`, `/moods/:mood`, `/people`, `/authors/:id`,
`/collections/:id`, `/series/:id`, `/reading-paths/:id` (§18.9), the discovery rails inside
`/library`, directory lists (§39), the challenge, request and wishlist boards (§18.2, §18.5), and
the e-mail digest.

A surface added later inherits this contract rather than inventing an order; §26's route ownership
table names the owning module, and a new surface without a `sort` parameter is a defect.

## 43.2 The vocabulary

One enum, everywhere, documented and translated once:

| `sort` | Meaning | Exactness |
|---|---|---|
| `for-you` | the §16 engine blend and the reader's recipe | a permutation (see 43.3) |
| `new` | publication or update event order, from the §4.3 event log rather than a row timestamp | exact |
| `updated` | last publication event | exact |
| `top` | §15.10's quality signals: completion rate, positive-feedback ratio, recency and update velocity, bibliography quality | exact, never taste-steered |
| `trending` | time-windowed with §16.14's decay | exact |
| `best-match` | literal query relevance; search only | **never taste-steered (§15.10)** |
| `az` | alphabetical; people, tags, collections | exact |

An unknown value is a validation error naming the accepted set, never a silent fallback.

## 43.3 `for-you` is a permutation, never a filter

The reachable set for a given filter is **identical under every `sort` value**. `for-you` changes
the order of results and the page they appear on; it never removes one, never truncates the last
page, and never changes a count. Pagination must be able to walk to the final item of the
underlying set under `for-you` exactly as it can under `new`.

This is the section's load-bearing rule. A taste-skewed default that quietly reduces reachability is
a shadowban (§19.7) applied by ranking instead of by moderation — invisible by construction, because
§0.3 forbids explaining the order, and unaccountable for the same reason. A test asserts set
equality: for one fixture, the union of pages under `for-you` equals the union under `new`, in both
directions, including for a work `for-you` ranks last.

## 43.4 Defaults

- **Signed in with a profile:** `for-you`, unless the operator configures otherwise per surface.
- **Signed in with no profile:** `for-you` must be indistinguishable from the baseline order. §16's
  acceptance already requires the fallback; this makes it observable.
- **Anonymous:** the surface's neutral order (`top`, `new` or `trending`). `for-you` is refused for
  anonymous traffic while the instance's declared topics are empty or all `public = false`, because
  the *ordering itself* would publish a private theme on the front page (§0.4.3, §16.16.2). With at
  least one public topic, a taste-skewed default for anonymous readers is permitted and the
  mechanism may be documented.
- **Stickiness:** the choice is per-pseud and remembered across sessions, mirroring §16.8's
  per-pseud dashboard layouts. It is a *sort choice*, not a dial — §16.5's weight remains the only
  influence control, and there is no per-surface strength setting.

## 43.5 Composition rules

A `for-you` page is assembled in the order the implementation already uses for `/discovery`
(`crates/app/src/routes/discovery.rs`): shared candidate fetch → blend → silent reordering
(half-life §41.1, operator affinity §16.3) → diversity reservations → paginate. Consequences:

- **Rank after the shared fetch.** Per-reader ordering is never part of a shared cache key; the
  candidate pool stays cacheable and only the ordering is per-reader (§10.4's cache boundaries).
- **§16.4's diversity budget applies per surface**, not only on `/discover`. A reservation that
  holds on one page and not the next just moves the collapse it prevents.
- **Every candidate still passes §16.1's shared eligibility rules.** Ordering is the last step, not
  a bypass.
- **The `reason` field travels with `for-you` items** (§16.1) and obeys §16.16.2: a reason may name
  the reader's own terms, and instance terms only for a topic declared `public = true`.

## 43.6 Measurement

The operator's discovery page reports, per surface and per period: what `for-you` surfaced, what
each explicit sort surfaced, the overlap between them, and the share of surfaced items that had
never been surfaced before. This is §16.13's "the slot's effect is measured and reported" extended
to every browse page, and it is the only way an operator can see `for-you` collapse into the same
forty works on every page. Measurements are aggregate; no per-reader ordering history is exposed to
anyone, including the operator (§3.7).

## 43.7 Acceptance

- Every §43.1 surface accepts the §43.2 vocabulary and answers an unknown value with a named error.
- Under two different `sort` values, the reachable set for one filter is identical, counts included.
- `for-you` with no profile matches the baseline order exactly.
- An anonymous reader on an instance with no public topic is never served a taste-skewed default,
  and no reason field names a theme term on any anonymous page.
- An exact or literal query is not reordered by any profile, at any weight (§15.10).
- The sort choice survives a new session and does not leak across pseuds.
- Per-surface diversity reservations hold under the §25.4 load profile.
- A `for-you` page lands within the timing budget of the same surface's `new` page; ranking happens
  once per page over a bounded candidate pool, not once per item.

## 43.8 What this section deliberately does not do

- **No taste-steering of exact search.** §15.10's rule is untouched; `for-you` is an ordering among
  eligible results, and a literal query is not a recommendation request.
- **No per-surface influence dial.** One dial (§16.5) governs instance influence; this section
  governs display order only.
- **No new privacy setting.** Defaults follow §0.4.3's existing topic-visibility rule. This section
  introduces no separate "recommendations on browse pages" consent, because the reader's existing
  dial and sort choice already cover it.
- **No reordering of a path, series or curated list.** §18.9 is explicit that a path never reorders
  its stops: `for-you` orders the *list of paths*, never the contents of one.
- **No change to `top`.** The quality ordering stays as §15.10 defines it; `for-you` sits beside it
  rather than replacing it.


---

# 44. Roadmap Consensus — an Elo-ranked, community-voted feature board

> **2026-09-23 addition.** Darkhold's roadmap has so far been decided by the
> operator alone. This section adds a public roadmap board where the community
> ranks feature ideas by pairwise consensus, so feature direction becomes a
> governance surface like any other (§19.13 asks the community about moderation
> *process*; this asks about *what gets built next*). The design is ported from
> FicHub's `fichub-consensus` crate (Elo from MaxDiff best/worst choices,
> kanban stages, trust-gated voting) with Darkhold's trust ladder (§19.1) as
> the voter gate. Curation of taste stays invisible (§0.3); **prioritization is
> public** — the operator always retains the right to move a card regardless of
> its Elo, and every move is in the public changelog.

## 44.1 Model

A **feature card** is one idea, stated in one sentence. Cards are seeded from
`docs/requirements.csv` (every requirement row is a card) and from user
suggestions; a suggestion whose text matches an existing card (normalized
comparison) attaches to that card instead of creating a duplicate.

| Field | Notes |
|---|---|
| `card_id` | UUID |
| `title` | one sentence, `NOT NULL` |
| `body` | what the feature is and why it exists, on the order of a page. `NOT NULL DEFAULT ''`; empty is a supported state. **2026-09-28 amendment** — see below |
| `category` | the requirements.csv `area` (discovery, economy, community, …) |
| `stage` | kanban stage, §44.2 |
| `elo_rating` | starts 1500.0 |
| `matches_played`, `times_best`, `times_worst` | counters |
| `suggestions` | attached user suggestions, count only |

Cards are **never deleted**; rejected ones move to the `rejected` stage and
keep their history. A card's stage is the operator's decision; its Elo is the
community's.

> **2026-09-28 amendment — the card body.** §44.1 originally defined a card as
> "one idea, stated in one sentence", and the board rendered the title alone.
> That was true while every card was a one-sentence row of
> `docs/requirements.csv` (median `requirement` cell: 47 characters). It is not
> true of the preservation brainstorm, whose 162 ideas are each a title *plus*
> a paragraph of rationale, and it is not true of a public, anonymously
> readable board: a stranger has nowhere else to learn what a card proposes.
>
> A card therefore gains a **`body`** — a page, not a paragraph. The rules,
> and the reasoning behind each:
>
> - **The board lists the title only.** The detail view
>   (`GET /api/v1/roadmap/cards/:id`, public) shows title and body. A voter who
>   must open a card to learn what it is is a voter who ranked a phrase.
> - **The body is a column, not a join.** It is edited with the card, travels
>   with it through a stage move, and is read on every detail view. A side
>   table would make every read a join and leave "a card with a row in one and
>   not the other" permanently on the table.
> - **`body` is `NOT NULL DEFAULT ''`.** The 667 existing cards and every
>   suggest-created card are valid without a backfill. Empty renders a
>   placeholder, not an error and not a blank area.
> - **Bodies live in `docs/requirements.csv`**, in a new `body` column
>   directly after `requirement`. That file is already the canonical feature
>   inventory (ADR 0023); a second inventory would be worse than a fat one.
>   Every row gets a body — a 667-row writing task, stated as such rather
>   than assumed.
> - **Arena ballots carry the body too.** A MaxDiff choice (§44.3) is a
>   judgement about a thing, and the ballot is where that judgement is made.
> - **Plain text, never Markdown.** Bodies are operator-authored, not
>   member-authored, so the `{@html}` question does not arise today; the rule
>   is written down so the next person to make bodies member-editable inherits
>   an answered question rather than an open one.
> - **The suggest endpoint accepts a body on creation** and does not edit an
>   existing card's body — §44.1 again: the stage is the operator's, and by
>   the same token the description is.
>
> `GET /api/v1/roadmap` grows from ~60 KB to ~600 KB on a 667-card board.
> Accepted, recorded in §44.5, revisited at ~3,000 cards.
> Full decision: `docs/spec-amendments/roadmap-card-bodies.md`.

## 44.2 Stages

| Stage | Meaning | Arena-eligible |
|---|---|---|
| `idea` | proposed, not yet ranked | yes |
| `up_next` | operator commits to build next | no (frozen) |
| `in_progress` | being built | no (frozen) |
| `finished` | built, not yet deployed | no (frozen) |
| `shipped` | live on the instance | no (frozen) |
| `medium_term` | planned within ~3 months | no (frozen) |
| `long_term` | planned, no date | no (frozen) |
| `rejected` | decided against, reason recorded | no (frozen) |

Only `idea`-stage cards enter the arena. The default config freezes everything
else; a config flag may unfreeze `medium_term`/`long_term` for re-voting.

## 44.3 Voting: MaxDiff arena

The arena serves a ballot of **four** `idea` cards. The voter picks the
**best** and the **worst** of the four. This is one MaxDiff observation,
translated to two virtual 1v1 matches (best beats the two unchosen; worst
loses to the two unchosen; best beats worst is implied, not double-counted).

Elo update per match, K-factor 32, expected score
`E = 1 / (1 + 10^((R_opp − R_self)/400))`:

```text
R' = R + K × (S − E),  S ∈ {1.0, 0.0}
```

Ballot selection is uniform-random over `idea` cards (uniform propensity is
what makes offline evaluation of the ranking unbiased). One ballot per
request; the served card IDs and their pre-match Elo are logged
(`consensus_ballots` table) so historical rankings can be reconstructed.

## 44.4 Who may vote

`TrustLevelPolicy`: voting requires TL ≥ 1 (any account past the new-user
gate). Suggesting a card requires the same. Moving cards between stages is
operator-only. The trust ladder (§19.1) supplies the level; no separate
voter table.

## 44.5 Surfaces

- `GET /api/v1/roadmap` — the board: cards grouped by stage, ordered by Elo
  within a stage. Public: anonymous readers see the board (transparency is the
  point), no session required. Each card carries its `body` (§44.1), which is
  why a 667-card board is a ~600 KB response. Accepted deliberately: the
  alternative — a lean list plus a fetch per click — trades one fat request for
  a fat request *plus* a loading state on the thing readers are being asked to
  read. Revisit at ~3,000 cards, where pagination becomes the answer.
- `GET /api/v1/roadmap/cards/:id` — one card in full, including `body`. Public,
  no session: same reasoning as the board. 404 with a coarse noun for an
  unknown id (§3.3).
- `GET /api/v1/roadmap/arena` — one ballot (4 idea cards + their pre-match
  Elo). Requires session, TL ≥ 1. Each card carries its `body`.
- `POST /api/v1/roadmap/arena` — `{ ballot_id, best_id, worst_id }`. Requires
  session, TL ≥ 1. One vote per ballot per account; a second vote on the same
  ballot is a validation error, not a silent overwrite.
- `POST /api/v1/roadmap/suggest` — `{ title, body? }`. Requires session,
  TL ≥ 1. Normalized-text match attaches to an existing card and does not
  overwrite its body (§44.1); otherwise creates an `idea` card with the body
  it was given. `body`, when present, is bounded (§44.1: a page, not a
  paragraph — the bound is 8,000 characters).
- `POST /api/v1/admin/roadmap/move` — `{ card_id, stage, reason }`.
  Operator-only. Records a changelog row.
- `GET /api/v1/roadmap/changelog` — public feed of stage moves with reasons,
  newest first, paginated.

## 44.6 Seeding from requirements.csv

`scripts/seed_roadmap.py` reads `docs/requirements.csv`, maps each row to a
card (`area` → category, status → stage: `implemented-locally-tested` →
`shipped`, `planned` → the stage named in §44.2 mapping, `unsupported` →
`rejected`), and upserts by normalized title so re-running is idempotent and
never duplicates. Cards already present are never downgraded: a `shipped`
card stays `shipped` even if the CSV row changes. The `body` column (§44.1)
is written on insert and refreshed on update, under the same
never-downgrade rule: a `shipped` card's *stage* is frozen, its *body* is not.

The script targets the deployed instance's database directly (Postgres on
thinkcentre) or the API (§44.5 suggest endpoint) — DB path for the operator,
API path for CI.

`--self-test` fails the run when any row has an empty `body`, alongside the
status-vocabulary check already there. Both are the same check: a tracker
whose columns or vocabulary grew without its tooling noticing stops being
evidence for anything, and it fails on a tool nobody runs on every change.

**Bodies are a hard gate, not a follow-up.** A card with no body is a title on
a public board, which is the state §44.1's amendment exists to end. The
seeder refuses to run against a CSV with empty bodies, so the arena cannot
ship 667 title-only cards by accident.

**Importing a non-CSV source.** Ideas that do not originate in
`docs/requirements.csv` (the preservation brainstorm, 2026-09-28) are
imported by a *generator*, never by hand-editing the CSV:
`scripts/import_brainstorm.py` parses the markdown, emits
`docs/ideas/preservation-brainstorm.csv` with the same seven columns, and the
operator reviews the generated rows before they are merged into
`docs/requirements.csv`. The generator imports `normalize_title` from the
seeder rather than reimplementing it — ADR 0023 records normalized-title
matching as the single key the whole dedup rests on, and two implementations
of it are two answers to "is this the same idea". The generated rows are
`PB-001`…`PB-162`.

A checkmark in the source file is **not** a stage. It seeds as `idea` and is
recommended to the operator for promotion through
`POST /api/v1/admin/roadmap/move` — the existing audited operator-only path.
§44.2 freezes `up_next` from the community's vote, so seeding a checkmark
directly into it would hide 41 ideas from the arena on the strength of a
character in a text file.

## 44.7 Acceptance

- Two votes on the same ballot by one account: second is rejected with a named
  error.
- A `shipped` card never appears in an arena ballot.
- Re-running the seed script changes nothing (idempotence by test).
- The board is readable anonymously; voting and suggesting are not.
- A TL0 account's vote is rejected with a named error.
- Stage moves appear in the changelog with the operator's reason.
- Elo ordering within a stage is stable across identical ratings (tie-break by
  `matches_played` then `card_id`).

**Added 2026-09-28 (the card body, §44.1):**

- A card's body round-trips: written through the seeder, read back identical
  through `GET /api/v1/roadmap/cards/:id`.
- A card with no body reads as `''` and renders a placeholder — not an error,
  not a blank region.
- The board's card list is still title-only on screen, while the payload
  carries the body. The distinction is a rendering rule, so it is checked by
  the frontend test and by hand, not only by the API shape.
- An anonymous GET on the board and on the detail route both succeed; the body
  is not a members-only field.
- A suggestion that matches an existing card does not overwrite that card's
  body.
- A body over the stated bound is a named validation error.
- The seeder's `--self-test` exits non-zero on a CSV with an empty body, and
  on a status with no stage mapping.
- Re-running a seed against a board that already has the cards inserts nothing
  (§44.6 idempotence, now also covering imported rows).

# 45. Directory Category Governance — community-moderated categories and entry management

> **2026-09-24 addition.** The directory category system (§39.2) is extended
> with community governance: TL2 members propose category changes (rename,
> merge, deprecate, create), TL1 members vote, and decisions auto-execute
> when quorum is reached. Entry moderation (move/remove between categories)
> also supports quorum review. Taste never touches governance — §0.3 drawn
> plainly — and operator override exists for emergency cases.

## 45.1 Category lifecycle

Categories become DB rows with a state lifecycle:

- **active** — appears in category tabs, accepts new entries, votes count
- **deprecated** — hidden from new submission forms, existing entries remain
  visible with a deprecation notice, votes still count
- **merged** — a redirect to another category; entries are re-homed to the
  target category preserving their scores and votes (§39.3 no-cascade rule)

Category identity is the **slug** (URL-safe, stable). Renaming changes only
the human-facing label; the slug, all entries, scores, votes, and URLs
remain stable. A merge/deprecate preserves entry scores and vote rows — no
entry loses its history because the category changed.

Sources of categories:

- **seed** — built-in categories from §39.2 (`SEED_CATEGORIES`)
- **config** — `extra_categories` from TOML (upserted on startup)
- **community** — created through governance proposals

The config upsert on startup adds new configured categories but **never
resurrects** a category the community removed (hard delete refused).

## 45.2 Proposals and voting

- **TL2** may propose: rename, merge, deprecate, create category
- **TL1** may vote on open proposals
- **Flat weights** — every vote weighs 1. Taste affinity, trust level, and
  private preference are never part of governance (§0.3)

Quorum (per §19.4):

- **routine** (rename, deprecate): 2 votes required
- **high-impact** (merge, create, delete): 3 votes required

Auto-execution: when the deciding vote reaches quorum, the category change
applies in the same transaction as the vote. No operator action needed.

TTL: 14 days. Proposals that never reach quorum are closed as `expired`
and remain in the public changelog for transparency.

## 45.3 Operator override

- Operator may **veto** any open proposal with a reason (recorded in audit)
- Operator may **freeze** all category governance via config switch
  (`directory.governance.frozen`) — no proposals or votes accepted
- Operator may **emergency deprecate** per §19.5 (instant, no quorum)
- **Single-admin degradation**: frozen = "no proposals, no votes"; never
  breakage of the existing category system

## 45.4 Anti-churn guards

All named errors, never silent rejection:

- **72h cooldown** — a category may only be the target of one proposal per 72h
- **5 open proposals** — a category may have at most 5 concurrent open proposals
- **32 categories** — soft ceiling on active categories (operator-raiseable)
- **per-target exclusivity** — only one open proposal per (target, action) pair

## 45.5 Public changelog

- Every category event (proposal, vote, execution, veto, expiry) is recorded
  in `category_changelog` and visible anonymously via `/directory/governance`
- §20.3 quorum-vote credit applies: voters earn curation credit for votes
  that reach quorum

## 45.6 Entry quorum moderation

Directory entries (§39.1 entries) may be moderated across categories:

- **move** — an entry is relocated from one category to another, preserving
  its score and all vote rows
- **remove** — an entry is soft-deleted (per §39.3 removal rules: audit trail,
  no cascade, votes preserved for review)

Both actions require quorum (2 independent TL2+ voters). The moderation
request opens a 14-day voting window. When quorum is reached, the action
applies automatically in the deciding vote's transaction.

## 45.7 Data model

```sql
CREATE TABLE categories (
    id              TEXT PRIMARY KEY,
    slug            TEXT NOT NULL UNIQUE,
    label           TEXT NOT NULL,
    state           TEXT NOT NULL DEFAULT 'active',
    merged_into     TEXT REFERENCES categories(id),
    source          TEXT NOT NULL DEFAULT 'seed',
    created_by      TEXT NOT NULL,
    created_at      TEXT NOT NULL
);

CREATE TABLE category_proposals (
    id              TEXT PRIMARY KEY,
    category_slug   TEXT NOT NULL,
    action          TEXT NOT NULL,
    payload         TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'open',
    yes_votes       INTEGER NOT NULL DEFAULT 0,
    no_votes        INTEGER NOT NULL DEFAULT 0,
    quorum_needed   INTEGER NOT NULL,
    closes_at       TEXT NOT NULL,
    created_by      TEXT NOT NULL,
    decided_by      TEXT,
    decision_reason TEXT,
    created_at      TEXT NOT NULL,
    decided_at      TEXT
);

CREATE TABLE category_votes (
    id              TEXT PRIMARY KEY,
    proposal_id     TEXT NOT NULL REFERENCES category_proposals(id),
    account_id      TEXT NOT NULL,
    value           TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    UNIQUE (proposal_id, account_id)
);

CREATE TABLE category_changelog (
    id              TEXT PRIMARY KEY,
    category_slug   TEXT NOT NULL,
    event           TEXT NOT NULL,
    actor           TEXT NOT NULL,
    document        TEXT NOT NULL DEFAULT '{}',
    created_at      TEXT NOT NULL
);

CREATE TABLE entry_moderation_proposals (
    id              TEXT PRIMARY KEY,
    entry_id        TEXT NOT NULL REFERENCES directory_entries(id),
    action          TEXT NOT NULL,
    target_category TEXT,
    status          TEXT NOT NULL DEFAULT 'open',
    yes_votes       INTEGER NOT NULL DEFAULT 0,
    no_votes        INTEGER NOT NULL DEFAULT 0,
    quorum_needed   INTEGER NOT NULL DEFAULT 2,
    closes_at       TEXT NOT NULL,
    created_by      TEXT NOT NULL,
    decided_by      TEXT,
    created_at      TEXT NOT NULL,
    decided_at      TEXT
);

CREATE TABLE entry_moderation_votes (
    id              TEXT PRIMARY KEY,
    proposal_id     TEXT NOT NULL REFERENCES entry_moderation_proposals(id),
    account_id      TEXT NOT NULL,
    value           TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    UNIQUE (proposal_id, account_id)
);
```

## 45.8 API block

```
POST   /directory/categories/propose        TL2+ — propose rename/merge/deprecate/create
GET    /directory/categories/proposals      public — list open proposals
POST   /directory/categories/proposals/:id/vote  TL1+ — vote yes/no
POST   /directory/categories/proposals/:id/veto  operator only — veto with reason
GET    /directory/governance               public — changelog + category state
POST   /directory/categories               operator only — direct create (bypass governance)
POST   /directory/entries/:id/moderate     TL2+ — propose move/remove entry
GET    /directory/entries/:id/moderation   public — list moderation proposals for entry
POST   /directory/entries/:id/moderate/:pid/vote  TL1+ — vote on entry moderation
```

## 45.9 Acceptance

- A renamed category keeps its slug, label changes only
- A merged category's entries re-home to target, scores and votes preserved
- A deprecated category rejects new submissions but existing entries remain
- A config upsert never resurrects a community-removed category
- A second proposal on the same target+action within 72h is a named error
- More than 5 open proposals on one category is a named error
- 32 active categories is the ceiling (named error at limit)
- Routine quorum = 2, high-impact quorum = 3
- Veto records the operator's reason and appears in changelog
- Frozen governance returns a named error on proposal/vote attempts
- Entry move preserves score and vote rows
- Entry remove is soft-delete with audit trail, no cascade
- 14-day TTL, expired proposals visible in changelog
- Category governance credit per §20.3 quorum-vote rules

## 45.10 Exclusions

- Taste-weighted ranking signals are never part of governance (§0.3)
- Entry voting (§39.4) is separate from entry moderation
- Category governance does not affect §39.1 internal references (works, authors)
- Does not replace operator_create for initial seeding

---

# 46. User Configuration — the customizable website belongs to its users

> **2026-09-23 addition.** Priority 1 (§0.2) has meant operator
> customization: themes, engines, widgets, challenges through the
> marketplace (§21) and tuning through §38. This section extends the same
> promise to the reader and writer: the user's experience of the instance
> is configurable at every level, with the same first-class treatment.
> The operator shapes the instance; each user shapes their own experience
> of it; neither is an afterthought of the other.

## 46.1 The principle

1. **Every user-visible behavior has a setting with a documented
   default.** Where a behavior is deliberately not configurable, the spec
   says so explicitly (as §45.10 and §38.6 do) — non-configurability is a
   decision, never an omission.
2. **Configuration is layered, and the layering is visible.** A user
   always knows whether a value is theirs, their account's, or the
   instance's.
3. **Defaults are safe and private** — §38.1's principles applied
   userward: a fresh account needs no configuration to read comfortably,
   and every default favors privacy (§7) over exposure.

## 46.2 Resolution hierarchy

Every configurable behavior resolves through one precedence chain:

```text
active context override → per-pseud setting → account default → instance default
```

- **Context overrides** are session- or surface-scoped — the reader
  typography panel for this reading session, a search URL parameter for
  this query. Never persisted unless the user explicitly saves.
- **Per-pseud settings** cover everything §7.2 already separates per
  pseud (profile, works, follows, messages, recommendations, bookmarks,
  reading history, dashboard, extensions, notifications, presence,
  language) plus reader, search, appearance, and community preferences.
- **Account defaults** are the fallback for any pseud that has not
  overridden, and the only level for the inherently account-scoped:
  security (§7), accessibility (§25.3), privacy floors, age policy
  (§7.3).
- **Instance defaults** are the documented per-key defaults in domain
  code — §38.1's principle 3, applied userward. Operators tune behavior
  through §38 keys; they do not set per-user defaults (§38.6 stands).

## 46.3 Storage and API

Settings live in **per-domain tables, never one JSONB blob** — migration
0002's founding decision ("different defaults and different lifecycles,
so different tables") governs every new namespace. `privacy_settings` and
`content_settings` (§7) are the pattern: key–value rows scoped by
`account_id` or `pseud_id` with partial unique indexes.

The API follows the existing settings route family (§26):

```text
GET    /api/v1/settings/:namespace        → resolved merge, with per-key _source
PATCH  /api/v1/settings/:namespace        → write at active level (pseud if
                                            one is active, else account)
DELETE /api/v1/settings/:namespace/:key   → drop override, inherit next level
GET    /api/v1/settings/export            → resolved settings document (§46.6)
POST   /api/v1/settings/import            → validated import (§46.6)
```

- Writes validate against the namespace's registered key set; unknown
  keys are rejected with a named error, never silently dropped.
- `_source` per key is `context` | `pseud` | `account` | `instance`, so
  the UI marks customized values and offers reset at every level.
- Every settings write records an audit-log row (the existing governance
  audit table): who, when, namespace, key, old value, new value.
  Retention follows §24 policy; the audit is for account recovery and
  abuse investigation, not surveillance.

New namespaces and their tables (next free migration number):

```text
search_settings      (pseud)   default filters pre-populating every search surface
content_filters      (pseud)   blocked tags/fandoms/warnings, server-enforced
notification_routes  (account) per-event channel routing, extending §17.5
```

## 46.4 Namespaces

| Namespace | Level | Home |
|---|---|---|
| privacy | account + pseud | §7, `privacy_settings` |
| content | account | §7, `content_settings` (rating ceiling) |
| content_filter | pseud | §46.3, `content_filters` — new |
| reader | pseud + per-work | §9.2 typography and per-work layout; defaults per pseud |
| appearance | account + pseud | §6 presets, accent, reader themes, bundle export |
| accessibility | account | §25.3 |
| search | pseud | §46.3, `search_settings` — new |
| notifications | account + pseud | §17.5, extended by `notification_routes` |
| discovery | account + pseud | §16.5 dial, feed toggles, §16.8 dashboard |
| community | pseud | §17 forum and messaging preferences |
| library | pseud | §14 shelves, history, auto-add rules |
| writing | pseud | §8 editor defaults, feedback-preferences template |
| translation | account + pseud | §22 reading languages, permissions |
| extensions | account + pseud | §21 update and data-sharing preferences |
| import | account + pseud | §11 destinations, formatting |

The full key inventory per namespace is **data in the domain crates**,
validated at the boundary — this spec states contracts, not
enumerations. Search defaults map bidirectionally onto the §15.4 query
language: the structured object is canonical, the query string a
serialization for display and sharing. Saved presets are §14.2 saved
searches — one mechanism, no duplicate.

**Content filters are enforced server-side** on every query, feed,
recommendation, and notification pipeline — a blocked tag never reaches
the client. Filter chips in the search UI show a lock, not a dismiss
button; only the settings page removes a content filter.

## 46.5 The settings surface

- `/settings` groups by domain (reader, search, privacy, …); every
  section deep-links (`/settings/reader#typography`).
- Inherited values display provenance — "(account default)", "(instance
  default)" — with a customize affordance; every level has a reset.
- **Settings search is client-side**, built from the same schema
  definitions that validate storage; labels, descriptions, and keywords
  come from the §6 message catalogs per locale. The §6.4 command palette
  indexes settings alongside pages; selecting a result deep-links with
  the section open. No server-side settings index exists.
- **Inline surfaces sync back**: the reader toolbar writes per-work
  overrides and offers "set as default" (→ `reader` namespace); search
  filter chips are context overrides with "save as default" (→
  `search`); dashboard drag-and-drop writes the dashboard layout
  (§16.8); "hide works like this" appends to `content_filters`.

## 46.6 Portability

Export produces one resolved-settings JSON document. Import validates
against the target instance's schemas, applies the compatible subset,
and lists incompatibilities (e.g. a theme UUID absent on the new
instance) for manual resolution. This generalizes §6's appearance bundle
to the full settings surface.

## 46.7 Invariants

1. Content filters are never bypassable from a surface — only from the
   settings page (§46.4).
2. The age state machine (§7.3) locks the rating ceiling; no settings
   surface can raise it.
3. Settings never reveal taste internals (§0.3): the §16.5 dial exposes
   the choice, never the score, dimensions, or weights behind it.
4. No setting overrides a foundational protection (§0.3).
5. Settings are not content: excluded from search indexes, federation,
   and the public API; only the owner reads their own settings.
6. Every write is audited (§46.3).

## 46.8 Acceptance

- Resolution order holds — context beats pseud beats account beats
  instance — and `_source` reports the winning level for every key.
- Deleting an override falls back to the next level; the UI reflects the
  new provenance.
- An unknown key in a PATCH is rejected with a named error.
- A blocked tag is absent from search results, feeds, recommendations,
  and notification payloads — verified server-side, not by UI hiding.
- A declared minor's rating ceiling cannot be raised from any settings
  surface.
- Export → import on a second instance applies the compatible subset and
  reports the incompatible keys.
- The command palette finds "font" → Reader → Typography and deep-links
  with the section open.

## 46.9 What this section deliberately does not do

- **No single `user_settings` JSONB table.** Per-domain tables stand
  (migration 0002's decision).
- **No server-side settings search index.** Search is client-side from
  schema definitions; a per-locale index table is over-engineering.
- **No personal search-history store.** §14.2 saved searches cover
  intentional persistence; §18.5 demand aggregates stay aggregate.
  Deferred, not forgotten.
- **No operator configuration of per-user defaults.** §38.6 stands:
  instance config is global.
- **No settings federation.** Settings are account data, never exchanged
  between instances; portability (§46.6) is user-initiated file
  exchange.


# 47. Ranking — the substrate the discovery mechanisms plug into

> **2026-09-30 addition.** §30.7 and §43.3 define what `for-you` must *be*
> (a permutation, never a filter; the aligned set; the trust bar). They do not
> define how a candidate becomes ordered, and no scoring function exists in the
> tree to modify: `personalized_recommendations` orders by `w.updated_at DESC`
> and `public_recommendations` orders by the same. The M45 "gaps review" block —
> 45 rows — assumes a ranking substrate with Scout credit, an exposure floor,
> exploration slots, propensities, and MMR re-ranking. This section builds that
> substrate and pins the contract the mechanisms plug into.
>
> **The order in this section is forced, and two rows are marked retrofit-critical
> in `requirements.csv` for a reason that cannot be argued with: once ranking has
> shipped, an interaction that was not logged with its selection propensity
> cannot be recovered afterwards.** There is no backfill. §47.3 (propensity
> logging) and §47.4 (interaction tagging) are therefore written *before* the
> first mechanism that depends on them, and M45-13/-11 must land before any
> scoring work, not after it.

## 47.1 The problem this section solves

Four things are currently true and one of them is a bug waiting to happen:

1. `personalized_recommendations` (`crates/db/src/discovery.rs:209`) selects by
   tag overlap and orders by `w.updated_at DESC`. There is no score.
2. `public_recommendations` orders by `w.updated_at DESC` as well.
3. Nothing records *why* a reader saw a work, or *how likely they were* to be
   shown it. So no mechanism can be evaluated honestly, and no offline
   evaluation is possible.
4. Nothing distinguishes an earned interaction from a bought one, so the first
   reading-club or bounty bonus silently becomes a ranking signal.

The last one is the reason this section exists rather than a pile of tuning
knobs. §0.3 is the project's privacy ban and it is drawn here too: taste is
inferred, never declared, and a ranking substrate that cannot tell an earned
engagement from an incentivized one will learn the cheaper one.

## 47.2 The ranking contract

`rank_works` is the one entry point. Every mechanism is a stage; the order is
fixed by this section and not by the caller.

```
candidates → [ineligible dropped] → [scored] → [interleaved: exploration slots]
           → [re-ranked: MMR + satiation] → [capped] → ordered result
```

**A stage may not reorder the pipeline.** A mechanism that wants a different
pipeline writes its own function and is called from a route, not from
`rank_works`. The reason is that the propensity log in §47.3 must describe the
distribution that actually produced the output; a mechanism that could reorder
the pipeline could emit results that the log does not describe, and the log is
the only thing making offline evaluation possible.

- **The output is a permutation of the candidate set**, minus dropped rows. It
  is never a filter that silently omits a work the reader was eligible for
  without an exclusion that was logged (§43.3).
- **Every ordered row carries its reason**: the stage that placed it, its
  score, and its propensity. A row with no reason is a bug, not a default.
- **Determinism.** Given the same database state and the same reader, the
  ordered result is byte-identical except for the exploration slots (§47.3),
  which are random by design and whose randomness is logged rather than seeded
  from the clock.

## 47.3 Selection propensity — logged from the first day

M45-13 (uniform-random exploration slots) is marked retrofit-critical, and this
clause is why.

- **Every impression records the probability that this reader would have been
  shown this work.** The log row carries `work_id`, `reader`, `slot_kind`
  (`ranked` | `exploration` | `exposure_floor`), `propensity` (a real in
  (0,1]), and `logged_at`.
- **`propensity` is the probability the item was *selected* into the position
  the reader saw it in, not the probability of appearing in the candidate set
  at all.** The distinction matters: inverse-propensity weighting corrects for
  selection bias using this number, so a propensity that is merely "was it a
  candidate" makes the correction wrong in a way no later analysis can detect.
- **No backfill exists and none is planned.** An interaction with no propensity
  is not repairable: the counterfactual that would have been logged is gone.
  Rows are therefore written in the same transaction that records the
  impression, and a row that cannot be written fails the impression rather than
  dropping the log.
- **Exploration slots are uniform-random over the eligible-but-unshown set**,
  not over the top-N. The slot's probability is `1/|eligible-unshown|`; a slot
  that has already shown a work to this reader has its probability recomputed
  against the reduced set, so consecutive slots are independent draws rather
  than repeats.

## 47.4 Earned and incentivized interactions are different rows

M45-11 (tagging incentives at write time) shares the retrofit-critical marking
for a different reason: an incentive introduced *after* an interaction has been
recorded cannot be subtracted from it.

- **An interaction carries a `kind`: `earned` or `incentivized`.** The kind is
  written when the interaction is recorded, not inferred later from which
  feature produced it.
- **Ranking counts only `earned` interactions.** An incentivized interaction
  still counts toward the author's own credit ledger (§17) and is still visible
  to the author; it is excluded from ranking signals specifically because
  crediting it would make the cheapest engagement the most valuable one.
- **Reading-club reads, topic-subscription reads, bounty reads, and
  taste-notification impressions are `incentivized` by definition.** Not "usually
  incentivized" — by definition, because the reader was routed there by the
  incentive rather than by the ranking.
- **§0.3 consequence: a detector's output is never sufficient to reclassify.**
  Generated-content posture (M45-12) may *require* disclosure, but it never
  silently converts an interaction's kind. Reclassification is an operator
  action, recorded.

## 47.5 The exposure floor

M45-15: every new work is guaranteed a minimum number of impressions.

- The floor is **per work, counted over a window**, not per reader: a work with
  zero impressions is surfaced to readers who have not seen it, independent of
  whether the ranking would have chosen them.
- **The floor cannot promote work above the trust bar** (§19.14, §30.7). A floor
  impression is still an impression with a propensity, and it still respects
  content filters — the floor is a guarantee of *opportunity*, not a guarantee
  of delivery to a reader who filtered it out.
- Because the floor draws from readers who did not ask for the work, these
  impressions carry `slot_kind = 'exposure_floor'` and a propensity reflecting
  the pool they were drawn from. Otherwise the exploration data the floor
  generates would be indistinguishable from ranked impressions, and M45-13's
  inverse-propensity scoring would be silently biased by them.

## 47.6 Variety: MMR and satiation

M45-49: "three angst fics in a row nudges the next pick toward fluff."

- **MMR (maximal marginal relevance) re-ranks the top of the list**, with
  `λ` trading relevance against diversity. It re-ranks; it does not filter.
  Every work that entered the aligned set leaves it still present (§43.3).
- **Satiation is a per-reader running state over recent picks**, decaying with
  time so a reader who returns after a week is not still saturated from last
  week. Satiation applies to the *tag distribution* of recent picks, not to
  authors: the §47.6 problem being solved is "three angst fics in a row", which
  is a tag property.
- **Satiation is a nudge, not a ban.** A reader who has asked for nothing but
  angst keeps getting angst; the term raises the score of alternatives, it does
  not exclude the category. A hard exclusion here would be a filter, and §43.3
  forbids filters.

## 47.7 Scout value

M45-10 replaces overlap-based resonance in curation credit.

- **Scout value credits engagement with works that later earn a high operator
  rating or vanguard consensus, weighted by how obscure the work was at the
  time of engagement.** The obscurity weight is what makes this "scouting"
  rather than "being early to a popular thing" — without it, the mechanism pays
  the largest audience, which is the opposite of its purpose.
- **Obscurity is measured at engagement time and stored**, not recomputed from
  the present. A work that was obscure when read and popular now must still
  score as an obscure read, or the mechanism pays whoever happened to arrive
  early, which is measurable and would be gamed immediately.
- **This is a credit mechanism, not a ranking one.** Scout value is computed for
  curation credit (§17) and does not directly influence `rank_works`. A reader
  does not get better recommendations because they scouted well; an author does
  not get ranked higher for being scouted. Keeping them separate is what stops
  the two feedback loops from amplifying each other.

## 47.8 Invariants

- **A reader never sees their own work in `for-you`.** Already true
  (`personalized_recommendations` excludes the account's own pseud ids) and
  unchanged here.
- **Content filters apply at every stage**, including exploration slots and
  exposure-floor impressions. The aligned set is computed from the filtered
  candidate set, so a floor impression cannot route around a filter.
- **Every ordered row has a logged impression with a non-null propensity.**
  Asserted, not assumed: the test in `crates/app/tests/` breaks the
  impression write and requires the ranking call to fail.
- **The output is a permutation of the filtered candidate set.** A row dropped
  after the aligned-set computation carries an exclusion reason.

## 47.9 Acceptance

- `rank_works` orders by score with exploration slots interleaved, and every
  returned row has an `Impression` row with `propensity > 0` — both engines.
- With exploration slots disabled, two calls with the same database state return
  byte-identical ordering.
- An `incentivized` interaction raises the author's credit ledger total and
  leaves every ranking signal unchanged.
- Three consecutive picks sharing a tag raise the fourth pick's diversity term;
  with `λ = 1.0` the ordering is identical to no MMR at all.
- Scout value for an engagement on a work that was obscure then and popular now
  is unchanged from the value computed at engagement time.
- The exposure floor gives a zero-impression work impressions without promoting
  it past the trust bar or past a reader's content filter.

## 47.10 What this section deliberately does not do

- **No learning-to-rank and no embeddings.** The substrate is explicit scoring
  with recorded reasons. A model can be added behind `rank_works` later without
  changing the contract; adding one now would mean the offline evaluation in
  §47.3 has nothing to evaluate yet.
- **No operator-tunable weights in this section.** §38.6 governs instance config,
  and M45-48 (hardware-aware presets) and M45-45 (versioned blendable taste) own
  weight configuration. Two places to set a weight is one too many.
- **No rewriting of `personalized_recommendations`'s tag-overlap candidate
  selection.** It decides *who is eligible*; §47.2 decides *in what order*. The
  split is deliberate — eligibility is a privacy and trust question (§30.7),
  ordering is a taste question, and merging them would put ranking weight behind
  the trust bar.


# 48. The Firefox companion — a browser extension over `/api/v1`

> **2026-09-30 addition.** §7.11 promised a browser extension. This section is
> that promise, made concrete: what the extension may do, what it must not do,
> and where the line between the client and the server sits.
>
> **Forked from `github.com/8ullyMaguire/ao3-reading-companion`** (MIT, 4 commits,
> ~17.5k lines, 41 passing tests), a Firefox MV3 extension that scores AO3 fics
> on-device. The architecture is reused; the recommender is not. The reasoning is
> §48.2 and it is not a stylistic preference.
>
> Separate repo: `~/code-local/rust/darkhold-companion`. This section specifies
> the **contract between the two repos** — the API surface the extension depends
> on and the guarantees it relies on. The extension's own spec lives in its repo.
> Its implementation plan is `darkhold-companion/docs/PLAN.md`, forked from
> upstream `8753a64`.

## 48.1 What is being forked, and what is not

The upstream repo is a self-contained AO3 recommender. Adopting it wholesale would
give Darkhold two rankers that disagree, so the split is explicit:

| Upstream component | Fate | Reason |
|---|---|---|
| `manifest.json` MV3 + gecko shape | **keep, retarget** | Firefox-only was already the case |
| `feed.html/js/css` (2882 lines) | **keep, rewrite data layer** | the feed UI is the point of the fork |
| `myreading.*` (874 lines) | **keep, retarget** | reading-list UI maps onto §9 |
| `preferences.*`, `onboarding.*`, `popup.*` | **keep, retarget** | settings UI maps onto §46 |
| `parsers.js` (447) | **replace** | parses AO3 DOM; Darkhold has JSON |
| `scoring.js` (407) | **delete** | §48.2 |
| `db.js` taste/affinity stores (552) | **delete** | §48.2 |
| `dislike.js` (1021) | **delete** | content filters are server-side (§30.7) |

Row counts verified against the fork at upstream `main`: `feed.js` 2882,
`myreading.js` 874, `preferences.js` 1825 + `onboarding.js` 744, `scoring.js` 407,
`db.js` 552, `dislike.js` 1021, `parsers.js` 447 — 17,575 lines across 25 files,
41 tests passing under `node --test`.
| `test/` (41 tests) | **port the shape, rewrite the cases** | see below |
| `docs/SPEC-integrate-kindred.md` | **read, do not carry** | describes AO3 integration |

Deleted code is deleted on purpose and this section says why, so a later session
does not "restore" it as a missing feature.

## 48.2 The server is the only ranker

**The extension never scores, ranks, or holds a taste profile.**

The upstream design ranks on-device: an IndexedDB store of preferred tags with
user-set weights, author affinity accumulated from completed reads, and **seven**
hand-tuned feed rows — `similar_to_tastes`, `discover_new`, `popular`,
`hidden_gems`, `your_authors`, `completed_long_reads`, `fresh_chapters`
(`scoring.js:19`) — each with its own jitter constant. That is a good design *for a
site with no ranking of its own*. Darkhold has one — §47, built 2026-09-30 — and
having a second one is not a feature:

- **The feeds would disagree.** §47.9 requires `rank_works` to return a
  byte-identical ordering for the same database state. An on-device scorer makes
  that untestable: the extension's order is a function of a local IndexedDB the
  server cannot see.
- **Propensities would be lost.** §47.3's propensity is the probability the reader
  *would* have been shown the work, and inverse-propensity scoring (M45-13) divides
  by it. An impression the extension invents has no defensible propensity, so it
  cannot enter the offline evaluation at all — it would have to be discarded, and
  a discarded impression is worse than none because it looks like data.
- **Incentives would be undiscriminable.** §47.4 requires an interaction to be
  `earned` or `incentivized` *when it is recorded*. A read the extension reports
  later, out of band, cannot carry that classification truthfully.

So the extension is a **surface**, not a brain. It renders what `/api/v1` returns
and reports what the reader did. This is the same reasoning as §33.3's decision to
record a slot's reasons at serve time rather than recompute them: "a recomputed
explanation would be a plausible-looking lie."

**What this costs, stated plainly.** The upstream extension's main appeal is that
it needs no server and shares nothing. A Darkhold reader using this extension must
be signed in to a Darkhold instance. That is a real loss of the upstream
property, and §48.9 does not pretend otherwise.

## 48.3 The API surface it depends on

The extension calls `/api/v1` only, with the reader's session cookie
(`credentials: "include"`). Routes below were read out of the tree on 2026-09-30,
not assumed — and one of them is not what the feature needs, which is a finding
rather than a typo:

| Capability | Route as it exists today | State |
|---|---|---|
| Recommended feed | `GET /api/v1/discovery` | exists |
| Feed with reasons | `GET /api/v1/discovery` has no `explain` param | **does not exist** — see below |
| Reading history | `GET /api/v1/library/history`, `DELETE /api/v1/library/history/{id}` | exists |
| Reading notes | `GET/PUT /api/v1/notes`, `DELETE /api/v1/notes/{id}` | exists |
| Library / works | `GET /api/v1/works`, `GET /api/v1/works/{id}` | exists |
| Kudos | `POST /api/v1/works/{id}/kudos` | exists |
| Reader's taste vector | `GET /api/v1/discovery/taste-profile/me` | exists |
| Content filter state | `GET /api/v1/me/dnf`, `GET /api/v1/works/{id}/dnf/reasons` | display only (§48.4) |
| Streak | `GET /api/v1/me/streak` | exists |

**`GET /api/v1/discovery` does not take an `explain` parameter and does not return
§33.3's `SlotExplanation`.** §48.7 claims the upstream "why this?" breakdown fits
that shape; the *shape* does, but the endpoint does not yet produce it. There is
`/api/v1/operator/rec/shadow` and the `recommendation_slots` table behind it, so
the data exists — but what an ordinary reader may see about their own feed is
`/discovery/taste-profile/me`, which is a taste vector, not a per-item reason.

So the feed's "why this?" is **blocked on a server route that does not exist**, and
that is stated here rather than discovered during the port. Two ways out, and this
section does not choose:

- extend `GET /api/v1/discovery` to return per-item reasons from
  `recommendation_slots` for the requesting reader — the honest fix, and it makes
  §33.3's transparency apply to the extension too;
- ship the feed without per-item reasons and say so in the UI, which is a weaker
  product and a smaller change.

**Every route must be reachable with the reader's cookie and nothing else.** No
extension-specific API key, no separate token store. A browser extension that
carries its own long-lived credential is a credential-exfiltration surface, and
Darkhold's session model already has the right answer.

## 48.4 What the extension must not do

- **It must not filter.** Content filtering is §30.7 and lives on the server, with
  the filter applying at every stage including exposure-floor impressions (§47.5).
  An extension-side filter is a second, weaker implementation of a safety
  property, and it silently breaks the moment the extension is not installed.
  `dislike.js` is deleted for this reason.
- **It must not hold a taste profile.** §0.3: taste is inferred, never declared.
  A local weight store is a declaration, and §0.3 is a ban, not a preference.
- **It must not send page contents anywhere.** No scraping works back to Darkhold
  as bodies — §47.5's floor exists precisely so the *server* decides what a reader
  is shown. An extension that reads a body the server did not offer re-opens the
  import-visibility question (M45-53).
- **It must not reimplement ranking.** §48.2.

## 48.5 Offline and multi-instance

Upstream is fully offline. This one is not, and the difference is stated in the UI
rather than discovered:

- **Offline shows the last cached feed, labelled as cached, with the fetch time.**
  A stale feed presented as current is a lie about the ranking, and §33.3 already
  established that a plausible-looking recomputation is worse than an admitted
  gap. Cache is a browser `storage` value, TTL one hour, never written to
  IndexedDB as if it were state.
- **Multiple instances are first-class**, because an instance is a person's
  community (§38.6: instance config is global, and settings are account data).
  The extension is configured with one base URL per browser profile and *refuses*
  to send credentials anywhere else. No "current tab's host" inference — a reader
  with a Darkhold tab open should not have their session cookie offered to it.
  The base URL is shown in the popup at all times, because an extension that talks
  to a server is one the reader should be able to see the name of.

## 48.6 Attribution and licence

Upstream is MIT, `Copyright (c) 2026 DisastrousClass`, published at
`github.com/8ullyMaguire/ao3-reading-companion`. The fork:

- keeps the upstream `LICENSE` **verbatim**, including the copyright line;
- adds `NOTICE` crediting both the copyright holder and the repository owner,
  because they are not the same name and the difference is unresolved;
- records the upstream commit in the fork's README, so the provenance is a
  fact rather than a claim.

The discrepancy between the copyright holder and the repo owner is **not** ours to
resolve and is flagged rather than quietly normalised. Confirmation is a
precondition of *release*, not of development: the code is MIT-licensed either
way, and stopping work over an attribution question would be the wrong trade.

## 48.7 What the fork gives that a from-scratch extension would not

- A working MV3 Firefox manifest with `data_collection_permissions` already set to
  `["none"]` — a claim Darkhold can keep honest because the extension now talks
  only to the reader's own instance.
- A feed UI with a per-item "why this?" breakdown already rendered
  (`buildMatchStrengthLabel`, feed.js:618), which §33.3's `SlotExplanation` shape
  fits directly.
- A settings and onboarding flow, 2569 lines between them, with the shape of a
  first-run taste calibration already in place — which maps onto Darkhold's own
  arena (§45-56) rather than inventing a second calibration.
- 41 tests and a `tools/check-read-filter.mjs` harness, i.e. a test *approach*
  already validated on this codebase's problem.

## 48.8 Invariants

- **The extension cannot produce a ranking the server did not produce.** No local
  ordering path exists in the forked code; `scoring.js` and the taste stores are
  absent, and a test asserts they stay absent.
- **Every reader action the extension reports is attributable to a §47 impression.**
  Actions without one are dropped, not guessed at.
- **The instance base URL is displayed and is the only host credentials go to.**
- **Cached content is labelled cached, with its age.** Never presented as live.
- **No long-lived credential is stored by the extension.** Session cookie only.

## 48.9 Acceptance

- The extension installs on Firefox 115+ as a temporary add-on and its feed
  renders from a live Darkhold instance.
- With the server unreachable, the feed shows the last cached copy, labelled, with
  its age — and does not present it as live.
- A work the reader's content filter excludes does not appear in the extension's
  feed, including in the cached copy.
- The extension issues no request to any host other than the configured instance.
- `grep` for `scoring.js`'s exported names and the IndexedDB taste store names
  returns nothing in the forked tree: the deletion in §48.1 is real, not a
  commented-out block.
- The upstream test approach is preserved: the fork's own tests run with
  `node --test`, with no build step and no runtime dependencies, as upstream has.

## 48.10 What this section deliberately does not do

- **No Chromium/Chrome build.** Upstream is `browser_specific_settings.gecko`
  only, and §48.1 keeps it that way. Adding a second browser doubles the testing
  matrix for a feature nobody has asked for. If it is wanted, it is a section
  amendment.
- **No cross-origin federation of extension state.** §48.5's multi-instance
  support means *one profile, one instance, chosen*. Exchanging recommendation
  state between instances would be §11.17 territory and needs its own section.
- **No AO3 support retained.** The fork exists to serve Darkhold. Keeping
  `parsers.js` and the AO3 host permission would mean shipping two products in one
  add-on and two privacy stories in one popup.

# 49. Taste signal — making the profile worth ranking on

> **2026-10-01 addition.** §47 gave the ranking a substrate: explicit scoring,
> recorded reasons, logged propensities. It has no way to *improve the reader's
> profile*. This section is the input side of that machine, and it adopts the
> gaps-review items M45-16, -19, -20 and the two dimension producers M45-14 and
> -35, which together are what makes a `TagWeights` row mean something.
>
> Source proposals: `docs/spec-gaps-design-review-2026-09-22.md` A5, A7, B1,
> B2, B6, C7, C11. Build plan: `docs/plans/m45-gaps-adoption.md` Phase 1–2.

## 49.1 The problem

§47.2's contract is honest about what a score is: the reader's tag weights, times
the work's tags. That makes the whole quality of the feed a function of one
question — *are the weights right?* — and as built they are whatever a reader's
incidental behaviour happened to produce.

Three specific ways they are wrong:

- **They are unaudited.** A tag the reader never meant to endorse counts as much
  as one they did, because nothing distinguishes an author-applied tag from a
  tag-stuffed one. A7: tag gravity makes tag-stuffing profitable, and the
  cheapest exploit is to apply a hundred tags to one work.
- **They are sparse.** A new reader has no weights at all, and
  `TagWeights::for_reader` returns an empty set, which §47.2 handles
  deterministically but which means the feed is engine order rather than taste.
  Two hundred labelled examples would fix that; a reader has neither the time
  nor the vocabulary to produce them unaided.
- **They are one-dimensional.** `dimensions_for` reads tags. Prose style, dialogue
  ratio and vocabulary richness are not tags, and they are what a reader
  reacting "loved the prose" is actually telling you.

## 49.2 Only confirmed tags count toward gravity

M45-16, from A7.

- A tag contributes to gravity **only if it is reader- or wrangler-confirmed.**
  Author-applied and machine-inferred tags are stored and displayed, and are not
  counted. The distinction is recorded per work-tag pair, not inferred at query
  time, because inference is how the distinction quietly stops existing.
- **A per-work contribution cap.** At most `N` tags per work contribute to
  gravity, and `N` is instance config (§38.6), default **5**. A work with fifty
  tags cannot outweigh a work with one that the reader genuinely reads. The cap
  is on *contribution*, not on display: all fifty tags are still shown and
  searchable.
- **Readers can flag an inaccurate tag.** The flag goes to Milestone 29's
  wrangling queue, and a confirmed-inaccurate tag is excluded from gravity
  immediately rather than at queue resolution — the point of the flag is that the
  reader who noticed should not keep paying for it meanwhile.
- This does **not** change what a work is or how it is filtered. It changes only
  what the ranker reads.

## 49.3 Work coordinates

M45-14, from A5. Four deterministic measures over a work's text:

| measure | what it separates |
|---|---|
| sentence-length variance | flat vs varied prose |
| dialogue ratio | prose-heavy vs scene-driven |
| vocabulary richness (type-token) | plain vs dense |
| chapter length distribution | single-sitting vs serialised |

- **Deterministic and reproducible.** Same text, same coordinates, on both
  engines. No model, no embedding, no randomness — which is what makes them
  comparable across a reader's whole history and therefore usable as a
  dimension.
- **Optional local embeddings only with M27's ML permission**, and off by
  default. Four deterministic measures are enough for the taste profile; an
  embedding is a fifth that costs the instance CPU it may not have (§53.2).
- Coordinates are computed **once at ingest** and stored. Recomputing them per
  request would put a full pass over every work in the path of every feed.
- A work too short to measure has **no coordinates**, and an absent coordinate is
  not a zero. A zero would mean "uniformly flat prose" and would rank against
  short-but-sharp works.

## 49.4 Rec blurbs as second summaries

M45-35, from C11. Where a reader's summary says "I suck at summaries", the best
recommendation note on the work is the second summary they actually wrote.

- The top-rated rec note is surfaced **beside** the author's summary, never
  instead of it, and always attributed and quotable.
- Only notes the author has **allowed to be quoted** are eligible. A rec note is
  a reader's words about someone else's work; surfacing it unquoted is a consent
  question, not a display one.
- The excerpt shown is bounded (a short pull, not the whole note), so the
  author's work is not displaced by commentary about it.
- Rec blurbs are **not** a ranking input. A reader who writes good blurbs does
  not get ranked higher. §47.7's separation of credit from ranking applies here
  for the same reason.

## 49.5 The tasting menu

M45-19, from B1. A calibration queue: summary plus a random 300-word passage,
rated in seconds, with a reason tag.

- **Items are chosen by uncertainty** (active learning), not randomly and not by
  popularity. The reader's time is the scarcest input in the system (§47.2's
  taste is calibrated against the operator's attention), so each sample is
  chosen to be the one most likely to change the model.
- **The 300-word passage is a sample, not a summary.** Prose style is visible in
  an excerpt; §49.3's coordinates need not be read off a full text to be
  labelled.
- **Reason tags are required**, not optional: prose, characters, pacing, trope
  execution, and a free-text "not for me: ___". The reason is the labelled
  signal; a bare rating teaches almost nothing, because "didn't like it" does not
  say whether prose or characterisation was the problem.
- A declined sample is **recorded as a negative with its reason**, not discarded.
  An active-learning queue that throws away the items it guessed wrong learns
  only from what it already knew.
- Sampling is bounded per session. A calibration queue that can consume the whole
  of a reading session is a chore, and a chore gets abandoned.

## 49.6 History import as cold start

M45-20, from B2. AO3, FFN and Goodreads bookmarks, kudos and read history,
imported through existing source credentials (M53).

- **Every reader is offered this.** It is not an operator-only tool; the gaps
  review's point is that two hundred labelled examples beat a quiz for any
  reader, and a quiz is the only alternative they have.
- **Imported signals are tagged as imported** and are distinguishable from
  organic ones everywhere they are read. They are not silently equivalent: an
  imported bookmark from 2019 is weaker evidence than a rating given today.
- **Import pulls in the work where it can**, subject to §51.4's visibility
  default: metadata and a link become visible, the cached body stays in the
  importer's private library until the author claims the work or grants
  permission. M45-53 owns that default; this section only refuses to violate it.
- **Import is idempotent and re-runnable.** A second import adds what is new and
  does not double the first.

## 49.7 Invariants

- **A tag a reader never confirmed never moves their ranking.** §49.2 is the
  filter, and it is applied at the point the weights are read rather than by
  cleaning the weights, so a newly-tagged work cannot retroactively change a
  stored profile.
- **The per-work contribution cap binds before the reader's weights are
  consulted.** A work cannot buy attention with tag volume (§33.2: no influence
  purchased).
- **Coordinates are reproducible.** Same text in, same coordinates out, on both
  engines, with no model and no randomness. A dimension that differs between
  runs is not a dimension.
- **An absent coordinate is not a zero.** Short works are unmeasured, and
  unmeasured never ranks against measured.
- **No sample is discarded for being a surprise.** Every queue item is either a
  positive or a negative with a reason.
- **Imported and organic signals stay distinguishable.** Everywhere, including in
  exports and in an access request.
- **Nothing here changes candidate selection.** §47.10's split holds: §49 decides
  what the ranker *knows*, never who is *eligible*.

## 49.8 Acceptance

- A work with fifty tags, all author-applied and unconfirmed, moves a reader's
  ranking not at all; the same work with three confirmed tags does. Both engines.
- With the contribution cap at 5, a work's sixth-through-fiftieth confirmed tags
  contribute nothing, and all fifty remain visible and searchable.
- A reader flags a tag as inaccurate: gravity drops for it immediately, before
  the wrangling queue resolves, and the flag is queued.
- Four works of identical tags and different prose styles produce different
  coordinates, and re-running the computation reproduces them byte for byte.
- A work under the minimum measurable length has no coordinates and does not rank
  against measured works.
- The tasting menu's next item differs from a random pick when uncertainty is
  concentrated, and the queue is bounded per session.
- A declined tasting item appears in the reader's profile as a negative carrying
  its reason.
- Importing the same history twice leaves the profile identical to importing it
  once.
- An imported bookmark makes the work's metadata visible and leaves its cached
  body private.

## 49.9 What this section deliberately does not do

- **No learning-to-rank, no embeddings, no ML.** §47.10 already refuses it, and
  §49.3's four measures are chosen to be computable without it. A model added
  here would have no evaluation data until §47.3's propensity logging has run.
- **No cross-reader taste pooling.** A reader's weights are theirs. Shared or
  inferred weights are a different mechanism (§50's blendable taste object,
  which is operator-facing, not reader-facing).
- **No tag deletion.** §49.2 changes what counts toward gravity; an inaccurate
  tag stays on the work, because it may be accurate for someone else.
- **No author-side styling.** Rec blurbs and coordinates are reader-facing
  signals. An author is not scored on them.

## 50 Reasons, dimensions, and canon-blind discovery

M45-24, M45-31, from B6 and C7. §49 established what a reader's profile is made
of. This section makes three of those things reach the served row: the *reason* a
reader gave, the *dimensions* a work measures, and works whose fandom the reader
has never signalled.

§49.3 (coordinates) and §49.4 (rec blurbs) are the existing spec for M45-14 and
M45-35 and are not restated here.

### 50.1 Reason-tagged kudos and line-level highlights

M45-24, from B6. Kudos already exist as a mechanism; this row is the **reason
column**, and a highlight that becomes a reason.

- **A kudos carries an optional reason from a fixed set** — prose, characters,
  pacing, trope execution, worldbuilding, and a free-text note. The set is fixed
  and enumerated, as §49.5's tasting reasons are, and for the same reason: a free
  text field is not reviewable and cannot be aggregated.
- **The reason is the signal, not the count.** Ten kudos with reasons train the
  profile; ten bare kudos do not. This is §49.5's rule restated for kudos, and the
  reason it is stated twice is that it is the clause most likely to be quietly
  dropped, since the count is the part that is obviously already implemented.
- **A bare kudos remains valid.** The reason is optional at the API. Making it
  required would push readers toward a rate-limit rather than toward a reason.
- **A highlight is a reason about a span, not about a work.** A highlight on one
  sentence says something narrower than a kudos on the whole work, and it is
  stored against the span with its own reason. Highlighting a sentence is not a
  way to raise a work's gravity: it counts once toward the work, as one signal.
- A deleted or edited work's highlights **go with it.** A highlight is a reference
  to a span of text that no longer exists, and keeping it would let the corpus of
  "what readers respond to" outlive the works it describes.

### 50.2 Fandom-blind discovery

M45-31, from C7. Some works belong to fandoms the operator's instance has never
heard of, and the tag-based ranker cannot surface them: a work tagged `stargate`
goes to readers who have `stargate` in their weights, and a reader who has never
seen that tag has no weight for it.

- **A work whose fandom is unknown to the reader is eligible, not just unknown to
  the instance.** The distinction is the whole mechanism: "unknown fandom" is not
  a synonym for "no fandom", and a tag a reader has never weighed is exactly the
  case §49.5's tasting menu samples for.
- **Canon-agnostic works are a class, not a score.** A work is eligible when its
  own text is readable without having read a parent canon. This is a property of
  the work, computed the same deterministic way §49.3 computes coordinates, so it
  is reproducible and not a moderator's judgement.
- **Surface as a labelled, bounded set.** Canon-agnostic works appear in a distinct
  place, not mixed into the main feed. A reader who does not know a fandom should
  meet it as "you may not know this fandom" rather than as an unexplained result
  outranking something they recognised.
- **They never outrank a recognised match.** §47.2's quality argument applies: the
  ranker is better than a coin flip when it knows the taste. Canon-blind works are
  offered where a wrong guess costs little and labelled as the guess they are.
- **No cross-reader pooling of what "canon-agnostic" means.** §49.9 already
  refuses cross-reader taste pooling, and a derived per-work flag computed from
  one instance's corpus is that reader's corpus, not the platform's.

### 50.3 Invariants

- **A reason is never invented.** No default, no inferred reason, no empty string
  stored as one. Absent means absent, and the profile treats a bare kudos as the
  weak signal it is.
- **A highlight counts once.** Many highlights on one work are many signals about
  spans and one signal about the work. A work cannot buy gravity with quote volume.
- **Coordinates and canon-agnostic flags are reproducible on both engines.** Same
  text in, same values out. §49.7's rule, and it holds for anything derived from
  text rather than from taste.
- **Canon-blind discovery changes eligibility, never ranking.** §49.7's last
  invariant holds: §50 decides who may be *considered*, §47 decides who is
  *shown first*.
- **Nothing here is a ranking input that a reader controls for the wrong reason.**
  §47.7 again — rec blurbs, kudos counts and highlight volume are not taste.

### 50.4 Acceptance

- A kudos with a reason trains the profile on that reason's dimension; the same
  kudos with the reason omitted trains nothing, and both are accepted by the API.
- A reason outside the fixed set is refused, and a free-text note alongside a
  valid reason is stored but never aggregated.
- Fifty highlights on one work move its gravity by the weight of one signal.
- Deleting a work deletes its highlights.
- A work in a fandom the reader has never weighed is reachable, and appears
  labelled as unfamiliar rather than mixed into the recognised results.
- A canon-agnostic work never outranks a recognised match for the same reader.
- Two works of identical tags and different prose have different coordinates, and
  recomputing reproduces them byte for byte on both engines.
- The top rec note appears *beside* the author's summary, never instead of it, and
  only when the author allowed quoting.

### 50.5 What this section deliberately does not do

- **No sentiment analysis on rec notes.** §49.9 refuses ML without evaluation data
  and §47.3 has not run long enough to have any. A rec blurb is displayed because
  a reader wrote it, not because a model scored it.
- **No highlight-to-kudos escalation or popularity mechanic.** A highlight is a
  reader's own note about a span. Turning it into a counter would be the same
  influence-purchase §33.2 forbids.
- **No automatic canon detection.** §50.2's class is computed from the text by the
  deterministic measures §49.3 already defines, not from a franchise database
  that would go stale and would need to be corrected by hand.

## 51 Generated content, and who gets credit for what

M45-12, from gaps review A3. The problem this section exists for is not that
generated fiction exists; it is that **anything paid for posting words can be
farmed with a language model**, and the incentive shape decides which behaviour the
instance pays for.

Three rules, and they are deliberately separable, because an instance that wants
generated fiction on its terms must not have to accept the incentive problems that
usually come with it.

### 51.1 Posture is instance policy, and it has exactly three values

- **Posture is `forbid`, `disclose`, or `allow`,** set by the operator. There is no
  per-work override and no per-author opt-in, because a posture a work can opt out
  of is not a posture — it is a suggestion, and `forbid` would be unenforceable.
- **`forbid` refuses at write time**, before the work row exists. A generated work
  on a forbidding instance never reaches the corpus, so no later process has to
  decide what to do with one.
- **`disclose` accepts and labels.** The work carries a visible generated-content
  marker, shown wherever the work is shown. Disclosure is per work and is the
  author's own statement: the platform does not assert it, because §34 already keeps
  classifiers away from sanctions and §51.3 keeps them away from assertions.
- **`allow` accepts and does not label.** An instance that wants generated fiction
  in its corpus does not have to run a disclosure UI it does not believe in.
- **The posture is recorded with the work, not looked up at read time.** A work
  published under `allow` does not become `disclose`-labelled because the operator
  later tightened the policy, and a `forbid` does not retroactively invalidate work
  already published. Policy changes prospectively; that is what makes it a policy
  rather than a retroactive judgement.
- **`forbid` is the default for a new instance.** `allow` is opt-in because it is
  the only value that changes what the corpus *is*, and an instance should have to
  say so out loud.

### 51.2 Credits vest on reader completion, never on posting

- **Author credit vests when a work reaches completion as judged by distinct trusted
  readers**, not when words are posted. This is the rule that answers A3's farming
  problem: the paid-for action becomes "was this finished and read", which a
  generator cannot farm, because generating the last chapter is not the expensive
  part — getting readers to finish it is.
- **Distinct trusted readers, not distinct accounts.** §33's trust tiers supply the
  set; the count is of *readers*, so one enthusiastic account with many pseuds does
  not vest credit on its own.
- **A credit already vested is not revoked** by later moderation, because the credit
  was for the completion event and not an ongoing endorsement. Revocation has its own
  path — §34's — and does not launder history through this one.
- **Un-vested credit is visible as un-vested** on the author's public profile. A
  reader deciding whether to follow someone should see what has actually been
  confirmed, not a number that could be either.

### 51.3 Attestation, and the line detectors do not cross

- **Bounty claims require an authorship attestation.** The claimant states the work
  is their own writing. The attestation is a statement, not a verification, and it
  is recorded with the claim so the record shows what was asserted.
- **Never sanction on detector output.** §34 already keeps classifiers away from
  sanctions and this repeats it for the most tempting case: a detector is the obvious
  tool here and it is the one tool that must not decide. False positives land on real
  authors, and the sanction is the part that cannot be walked back.
- **Detector output may be shown to a moderator as one input** to a human decision,
  labelled as unverified, and is never persisted on a work as a fact. A stored
  "this is generated" that a later query treats as ground truth is a sanction with a
  delay on it.
- **No work is withheld for being suspected.** `disclose` and `allow` differ only in
  labelling, and neither withholds.

### 51.4 Acceptance

- A new instance's posture is `forbid`; setting it to `allow` is an explicit operator
  action.
- Under `forbid`, a write declaring itself generated is refused and **no work row is
  created**.
- Under `disclose`, the same write succeeds and the marker is present on every
  surface that shows the work.
- Under `allow`, the same write succeeds and no marker is present.
- The posture stored on the work does not change when the operator later changes the
  instance policy; a later write does carry the new posture.
- A generated work authored by someone else is refused under `forbid` and accepted
  under `disclose` — the policy is about the work, not the author.
- Author credit is 0 immediately after publishing and only non-zero once enough
  distinct trusted readers have completed the work.
- Publishing more words does not increase un-vested credit for an already-vested
  author; a second work starts a new credit.
- A bounty claim records its attestation, and a claim without one is refused.
- No sanction anywhere in this system is derived from detector output.

### 51.5 What this section deliberately does not do

- **No AI detector as a gate.** §34's rule and §51.3's: the false-positive rate is
  the argument, and a gate cannot be walked back. The detectors that exist may inform
  a human and nothing else.
- **No per-author disclosure opt-out under `forbid`.** The posture is instance
  policy; an author's preference does not make a forbidden work acceptable.
- **No retroactive policy application.** Works published under an earlier posture
  keep it. Announcing a change and applying it to the past would relabel work its
  author agreed to under different terms.
- **No credit decay or re-vesting.** The completion event is a fact about a moment;
  scoring an author on whether readers *still* finish their work would turn credit
  into a ranking signal, which is §47.7's forbidden thing.

## 52 Taste leakage: what a public artifact gives away

M45-17, from A9. §0.3 forbids the administrator's taste profile being visible,
inferable, or hinted at through any user-facing label. §16.5 then concedes that
"public behavior may permit broad inference — do not promise mathematical
secrecy."

Those two are not in tension, but the reconciliation is not obvious, and A9 is the
place where the difference becomes concrete: **an instance is allowed to be
readable and is not allowed to be readable by a machine probing for a lens.**
The line is not what is inferable in principle. It is whether the artifact was
built to be read by a curious person or to be measured by someone scoring the
operator.

So this section is mostly about *how* the answer is surfaced, not about what it
contains. That is deliberate: a view that only listed what is inferable would be
a disclosure checklist nobody reads, and a view that only refused would be the
thing §16.5 explicitly does not promise.

### 52.1 The leakage view answers "what could someone infer", not "what do they know"

- **The view is an operator instrument, on `/admin/discovery`, and is not
  public.** It is for the operator deciding whether an artifact is too revealing,
  not for a reader and not for a plugin. A public "we hide N things" count would
  itself become a probe: the difference between the count now and after a
  configuration change is a measurement of the operator's taste.
- **Each row is an artifact and a coarse inference, never a dimension.** The unit
  is a thing a person could plausibly already know and put together — "standing
  bounties in this fandom pay promptly," "your work matched a standing bounty
  after a curation round" — rather than "your affinity for hurt/comfort is 0.7."
  A9's own framing is "what an observant user could infer," and an observer is a
  person, so a row that a person could state is in scope and a row that only a
  fitted model could state is not.
- **Absence of a row is not a claim of un-inferability.** The view enumerates what
  has been reviewed; it does not certify that nothing else leaks. Presenting the
  list as exhaustive would make it the most leak-prone artifact on the instance.
- **A row carries a disposition, and the default is to keep.** Each reviewed
  artifact records whether it stays as is, is coarsened, or is removed. Removing
  an artifact the operator wants is a policy change and belongs in the same
  proposal machinery as any other (§43), not as a side effect of reading a page.

### 52.2 Payouts are attributed to the instance, and are batched

- **A curation or bounty payout says "the instance paid for this", never "you were
  rated."** The two are the same transaction with different information content:
  the second tells a prober that one rating action occurred at one moment, which
  is a measurement of the lens. This is A9's second proposal and it is the one
  with the widest blast radius, since every standing-bounty and curation payout
  reads from the same path.
- **Payment is batched on a cadence the operator sets, never on the rating
  event.** Batching is not only about payout rows: a payment timestamp within
  seconds of a rating timestamp is itself a correlation an observer can use even
  without payout detail, so the batch interval bounds what an observer can infer
  about *when* as well as *whether*.
- **The batch is attributed to a window, and the window is stated in the
  attribution.** "Paid by the instance in the weekly round" is honest and carries
  no per-event signal; "paid because your work was rated highly" is not.
- **An author can be paid without any payout artifact existing at their
  pseud.** §0.3's boundary holds here too: the payout answers a supply question
  ("this kind of work is wanted") and is not a scoreboard.

### 52.3 The resonance label is owner-visible, coarse, and weekly

- **The owner-visible resonance label updates from a weekly batch, never on
  read or on the underlying event.** A9's third proposal, and the reason it is
  spelled as a batch rather than a delay is that near-real-time feedback turns
  the label into an oracle: an author who watches it tick after each event can
  infer the lens from the tick pattern, and a shared instance makes "watch it
  tick" something any reader can do.
- **The label is a coarse bucket, never a number, and never a score against
  others.** Something in the shape of "quiet," "steady," "noticed" — enough to
  tell an author their work is landing, not enough to rank. A continuous value
  with visible precision is a probe however coarse the units.
- **The label is owner-visible only.** It is never on a public work row, never in
  an API response a reader can see, and never in a plugin's view of a work. §0.3
  forbids the lens being inferable through any user-facing label, and this label
  is derived from the lens.
- **A weekly batch that has not run reports the previous value, and says it is
  stale.** A label that silently updates is worse than one that lags visibly,
  because an author reading it as current will over-read a movement that is three
  days old.

### 52.4 The prohibitions this section does not lift

- **Nothing here makes the taste vector readable.** §16.5's dial stays a dial,
  private taste profiles stay private, and this view is a summary of *artifact*
  risk rather than a dump of the profile that generates it.
- **Coarse is not the same as safe by default.** Bucketing and batching raise the
  cost of a single probe; they do not remove the signal, and the spec does not
  claim they do. §16.5's "do not promise mathematical secrecy" governs this
  section as much as it governs §16.
- **The view is not a compliance audit and does not block publishing.** It exists
  so the operator can decide with the information in front of them; a rule that
  refused to publish an artifact it could not clear would push the operator
  toward hiding the artifact's existence rather than changing it.

## 53 Faucets and sinks: the economy as an operator can read it

M45-18, from A11. A11's concern was inflation: "faucets have multiplied —
curation, referrals, topic bonuses, standing bounties, lifecycle multipliers" — and
its rule of thumb is the sentence this section has to make enforceable:

> **Faucets pay for signal or supply. Sinks convert credits into supply. Credits
> stay closed-loop and never cashable.**

§20.3 lists thirty-odd faucets and §20.2 a table of job costs. Read as a list,
that is thirty-odd rules and no shape. A11's contribution is the *classification*,
and the classification is the part worth enforcing, because it is the part an
operator can check without reading every row.

### 53.1 Every faucet and every sink declares which side it is on

- **A mechanism is a faucet, a sink, or neither, and it says so.** The
  declaration is stored, not inferred from the sign of its ledger entries. Signs
  are a *consequence* of the design and a bug in a faucet produces a negative
  amount, which is exactly the situation where inferring the side from the sign
  would be wrong.
- **A faucet pays for signal or supply.** Signal means an action that tells the
  instance something it did not know — a reader finishing, a reader saying why, an
  import bringing a work in. Supply means work, labour, or attention that makes
  the corpus better: an author publishing, a translator producing a chapter, a
  curator answering a drought.
- **A sink converts credits into supply.** It spends credits to obtain a thing,
  and the thing is the point. A sink that bought *rank* would be a purchase of
  ranking, which §0.3 forbids outright, so that is not a category any sink may
  declare.
- **Neither is allowed to be undeclared.** A mechanism with no declaration is a
  mechanism the operator cannot reason about, and a dashboard that silently omits
  it would be reporting a smaller economy than exists — which is the inflation
  problem restated.

### 53.2 What the dashboard shows, and what it refuses to show

- **The dashboard is a balance and a composition, not a leaderboard of
  mechanisms.** Per-window totals for faucets and for sinks, the net, and the
  ratio between them. An operator's question is "is this instance minting or
  burning", and one number answers it.
- **A net above a configured threshold is a warning, never an automatic
  throttle.** §0.3 makes bought ranking and bought trust non-negotiable, and a
  threshold that silently clamped would be the economy deciding what a reader may
  earn. The dashboard tells the operator; the operator acts (§43 proposal
  machinery), or does not.
- **Per-account balances are never in this view.** It is an economy view, not a
  ledger: §0.3's "readers control their data" means an operator looking at
  aggregate flow is doing something different from an operator looking at one
  person's balance, and only the first belongs here.
- **No mechanism is shown as "too generous".** Inflation is a property of the
  *total*, not of any row, and a dashboard that named a culprit would push the
  operator toward cutting the visible faucet instead of the invisible one.

### 53.3 The closed-loop guarantee is structural, not a policy statement

- **Credits are never cashable.** No mechanism, at any tier, converts credits
  into money or anything redeemable for it. §20.9 moves real money for *work
  purchases* and tips — a reader pays the author, not the author's credit balance
  — and the distinction is load-bearing: it is what lets §20.9 exist at all
  without becoming an exit.
- **There is no exchange rate.** A closed loop has no conversion, so a rate would
  be a rate out of the system. This is why the guarantee is structural: there is
  no number in the schema that could be pointed at money.
- **A credit that cannot be spent is a bug, and the dashboard says so.** Credits
  exist to be consumed by sinks; an unspent balance is either a reader who has not
  found a sink yet or a mechanism paying for nothing. Both are worth an operator's
  attention, and neither is a reason to invent an exit.
- **No credit purchase of any kind.** §20.1's ledger has an `earned|granted|
  purchased|held` bucket vocabulary, and `purchased` is where an exit would
  appear. It may be used only for credits granted in exchange for money already
  spent on this instance's work (a tip, a subscription month), never for credits
  sold.

### 53.4 What this section does not do

- **It does not set the faucet values.** §20.3's table is unchanged; the
  classification says what a faucet is *for*, not how much it pays.
- **It does not replace §9.7's caps.** A faucet with a cap is still a faucet, and
  the cap stays where it is.
- **It does not predict inflation.** The dashboard reports what happened in a
  window. Attributing a ratio to a mechanism would be the same error §52.2
  refuses — a payment standing in for a cause.

### 53.5 Hit rate: the operator's one number

The list this section answers asks for a north-star metric — "the share of feed
items you finish or rate ≥4" — and every other lever judged against it. The number
does not exist, and it is the cheapest thing here with the largest effect on every
other decision, because without it the operator is tuning blind and can only tell
whether a change helped by remembering.

- **Hit rate is defined over the operator's own signals, and over nothing else.**
  Of the works the operator was *shown*, the share they went on to finish or rate
  four stars or better. Two clauses, both deliberate: a work never shown cannot be a
  miss, and a work shown and never acted on counts as a miss rather than as
  absent — otherwise the metric rewards showing less.
- **It is a ratio with a denominator, never a bare count.** "Twelve hits" is
  indistinguishable between a feed of twelve and a feed of two hundred, and an
  operator comparing two weeks needs the rate.
- **It is scoped to a window and reports the window's own denominator.** A lifetime
  rate on a feed whose character changed three months ago is an average of two
  different questions.
- **It is operator-only, for §0.3's reason and not merely as convention.** On a
  single-reader instance a hit rate *is* a description of that reader's taste. It
  belongs in the operator view beside §52's leakage view and nowhere else, and it
  is never aggregated into anything a reader can see.
- **It is a diagnostic, not a target.** §53.2's refusal of automatic throttles
  applies here with more force: an instance that optimised for hit rate would
  surface only safe picks, which is the same narrowing §52.2 refuses. The number is
  read, not chased. A window with a very low rate is a statement about the recipe or
  the import mix, and the response is to change one of those deliberately.
- **It reports its own missing inputs.** With no ratings and no completions the
  rate is undefined, not zero: reporting zero would read as total failure and
  invite a change to a recipe that has simply not been tested yet.

**As built (`2026-11-02`, `M66-09`).** The store existed and nothing served it: `grep -rn hit_rate
crates/app` returned no route, so the one number this section calls the cheapest thing here could
only be read by writing SQL against the instance by hand. It now has a door,
`GET /api/v1/operator/hit-rate?window_days=N`, registered as the extension `operator_hit_rate`
(`default_on: true`, `toggle: operator`).

- **The window is clamped, not trusted** — `window_days` is bounded to `1..=365` and echoed back with
  `since`/`until` (unix seconds). The bound is what keeps "a lifetime average" out of a metric whose
  whole argument is that a rate is scoped to a window.
- **The window is half-open, `[since, until)`.** An impression served in the second the request
  arrives is not yet inside it. That is correct — a slot cannot be a hit before it is served — but a
  fixture that seeds "now" measures zero, which is how the first version of the test failed.
- **Undefined is a field, not an inference.** The response carries `"rate": null` *and*
  `"defined": false`; a client must never have to decide whether a null means "not measured" or
  "measured nothing".
- **Refusal is one shape.** A non-operator gets `404`, and an instance that does not run the
  extension also gets `404` (`MODULE_UNAVAILABLE`). A `403` for the first would confirm the surface
  exists, which on a single-reader instance is itself a statement about the reader; two different
  codes would let a caller map the operator's configuration from outside.
- **The pseud is the session's, else the account's first.** With no pseud there is no feed and no
  impressions, so the door answers `404` rather than inventing an account-wide number this section
  does not define.

Five tests in `crates/app/tests/operator_hit_rate.rs`; mutation-checked by making `defined` always
true, dropping the operator check, and removing the clamp — each fails exactly the named test.

### 53.6 Earned bookmark: the ratio that cannot be faked

The ideas list asks for a bookmark-to-hit ratio, on the argument that it is cheap to
compute and hard to fake: faking a bookmark costs one click and faking a completion
costs a reader's time. The argument is better than the feature's priority suggests,
because this is a **quality signal** rather than a ranking tweak, and §20.3's author
multipliers are where it would pay.

**The term needed defining first, and the definition has a real choice inside it.**
A "hit" could be a chapter view (`work_view_log`) — plentiful and free to inflate, since
a refresh costs nothing — or a `reading_status` transition to `finished` — sparse and
expensive to fake. A ratio whose numerator is the cheap signal measures nothing: any
ratio of bookmarks to views is a statement about how the reader browses.

- **A "hit" here is a completion, and it is `finished` alone — not §53.5's
  "finished or rated >=4".** The two definitions coexist deliberately. §53.5's hit
  answers "is my feed working?", where a four-star rating is real evidence that a
  reader engaged. This ratio answers "does this work earn the reader's time?", and a
  four-star rating on chapter one is not that: it costs one click, exactly what the
  ratio is meant to be measured against. Reusing §53.5's definition would put the cheap
  signal inside the expensive one.
- **It is per work, over a window, with the denominator reported.** Both counts are
  scoped the same way, because a ratio whose numerator is windowed and whose
  denominator is not measures a change in the denominator.
- **A work with no bookmarks is excluded, not counted as a ratio of zero.** A zero
  denominator is not a measurement; §53.5's "undefined, not zero" applies here for the
  same reason.
- **It is an input to §20.3's author multipliers and to nothing else.** It does not
  become a ranking signal, and it is never surfaced to a reader — a work's ratio is a
  statement about the people who read it, which is the same §0.3 reasoning that keeps
  the leak rate in the operator's view.

---

## 54 The personal concierge

Gaps review B4, tracked as M45-22.

> **Implementation note (2026-10-03).** Shipped at `baf297d`, tag
> `v0.56-concierge`; the page wired into the router at `08f7ac5`. Plan:
> `docs/plans/m45-22-concierge.md`. Where each piece lives:
>
> | Concern | Where |
> |---|---|
> | Migration | `migrations/*/0114_concierge.sql` — `concierge_sessions`, `wip_watches` |
> | Selector, budget cut, mood vocabulary | `crates/domain/src/concierge.rs` |
> | Persistence | `crates/db/src/concierge_store.rs` |
> | HTTP surface (5 routes, all behind `RequireSession`) | `crates/app/src/routes/concierge.rs` |
> | Candidate generation, shared with discovery | `crates/app/src/routes/discovery.rs::build_candidate_engines` |
> | The page | `frontend/src/routes/Concierge.svelte`, routed at `/concierge` |
>
> Two implementation facts a reader of this section would otherwise have to
> rediscover. **§54.7's parity** holds because both routes call
> `build_candidate_engines` — they did not at first, and the concierge served the
> discovery feed exactly reversed, because `render_queue` used the pluggable
> registry path while the default `rec_mode` is `legacy` and takes `blend()`.
> **§54.6's explained-empty** is the server's own wording, returned verbatim; the
> client has no paraphrase of it.
>
> Not implemented, deliberately: operator affinity and theme gravity, which
> discovery applies and §54 gives the concierge no `sort` parameter to expose them
> through. On an instance with affinities set, the two feeds may legitimately differ.

### 54.1 What this is, and what it is not

A private queue per reader, ranked by predicted enjoyment, with a **session
selector**: the reader states what kind of sitting they want before the queue is
built — "comfort read", "wreck me", "I have 20 minutes". Plus a watch list:
"tell me when this WIP completes" for fics being saved.

It is **not** a new recommender. §16.1a's registry and RRF blend already rank
works; §36.11 already specifies mood-based recommendation and a private mood
journal; §15.8 already fixes the mood vocabulary. This section is a **session
intent** input to that substrate, and it inherits rather than duplicates. Three
things follow from that, and each is a decision rather than an omission:

- **The queue is the blended output under a declared intent, not a separate
  ranking.** A second ranker would be a second thing to keep correct and a second
  place for the §43 ordering contract to be forgotten.
- **Mood is the only intent vocabulary in v1** (§54.2), because §15.8's list is
  curated and §36.11's journal already populates it. A reader who wants
  "comfort" has a vocabulary for it; a reader who wants "something that will make
  me cry" has §36.11's custom labels.
- **Time is a constraint on the queue's tail, never on its ranking.** Ranking by
  predicted enjoyment and *then* cutting to a budget is the only ordering that
  keeps "I have 20 minutes" from silently meaning "the algorithm now thinks short
  things are better" (§54.4).

### 54.2 The three selectors, and what each one actually constrains

| Selector | Reader says | It constrains | It does **not** constrain |
|---|---|---|---|
| Mood | a mood from §15.8, or a §36.11 custom label | the candidate set — works must carry that mood | the order within the set |
| Time | minutes they have | the tail — the queue is cut at the budget (§54.4) | which works are eligible |
| Both | a mood *and* a budget | candidate set, then tail | — |

A selector that filtered on order as well as set membership would be a second
opinion wearing a selector's clothes: "wreck me" and "comfort read" would return
disjoint rankings rather than one ranking under two stated intents, and the
reader could not tell which of the two they were looking at.

**Unrecognised mood names are refused, not guessed.** A session naming a mood no
node carries is a typo or a stale client, and quietly falling back to the
unfiltered queue would answer a different question than the one asked. The
response names the moods the taxonomy actually has.

### 54.3 The session is recorded, because "what was I in the mood for" is the whole point

Each queue render records the selector that produced it: the mood, the budget,
and the works returned. This is **private to the reader**, like §36.11's journal
and for the same reason — it is a record of the reader's own state.

It exists because §50's reason transparency says a reader is entitled to truth
about their own feed, and "these three works because you said comfort, on a
Tuesday, with 20 minutes" is the useful half of that. It is **not** a ranking
signal (§0.3): a session must never make one work outrank another in §16's blend.

Retention follows §11.15's `cache | aggregate` split: session rows are `cache`
and are dropped on the instance's own schedule. A session log is a record of
intention, not of reading, and nothing derives from it after the window closes.

### 54.4 Time budget: cut the tail, never re-rank

Given a budget of *T* minutes and a reader whose reading speed is known from
§36.11's progress sync, each candidate carries an estimated duration. The queue
is the blended ranking, accumulated in order, cut where the cumulative estimate
crosses *T*.

Three failure modes are named because each is easy to ship by accident:

- **A work with no duration estimate is not excluded.** It is placed at the
  natural midpoint of the queue's estimate range and marked
  `duration_unknown`. Dropping it would make the budget silently depend on how
  complete the archive's metadata is, and an archive with thin metadata would
  serve a shorter queue than a rich one for the same reader.
- **The cut is a prefix, so the queue is deterministic.** Two renders of the same
  session must produce the same list, or "the 20-minute queue" is not a thing the
  reader can have an opinion about.
- **The reader is told what was cut and why.** `truncated_at` names the index the
  budget bound at and `estimated_minutes` the total it was bound to. A queue that
  silently stops is indistinguishable from a queue that ran out of good matches.

If no reading-speed observation exists, the budget applies against the work's own
word count — which lives on `chapter_revisions`, aggregated per work the same way
the arena pool query does — at the default rate, and the response says which basis
it used. Guessing a personal rate is not available when there is no observation,
and inventing one would make the same request mean different things on a reader's
first day and their fortieth.

### 54.5 WIP completion watch

A reader may watch a WIP. When the work's status changes to complete, the reader
is notified once, through §14's existing notification door.

- **One notification per watch, ever.** Not per completion event: a work can be
  un-finished and re-finished by its author, and a reader who asked to be told
  does not want to be told twice.
- **The watch is cancelled by the notification**, not left to re-fire. An
  unrecognised completion must not leave a watch that will fire on the next
  unrelated edit.
- **A watch on a work that is already complete resolves immediately**, at watch
  time, with the same body as a later notification. Otherwise "watch this finished
  fic" appears to work and tells the reader nothing.
- **Withdrawing a watch is silent.** No notification says a watch was removed.

### 54.6 Invariants

- **The concierge never reads another reader's data.** Every candidate is scored
  from the requesting reader's own signals plus work-level metadata. A session is
  private in both directions: it exposes nothing about the reader, and it is
  built from nothing but their own history.
- **An empty intent is not an error.** With no selector the queue is the plain
  §16 blend, which is what `GET /discovery` already returns. The session layer
  must not be able to make the default path worse.
- **A selector that matches nothing yields an explained empty queue, not a
  fallback.** "No works carry `catharsis` and you have not read the others" is a
  true answer; the unfiltered queue is a different one.
- **The queue is a read.** Rendering one creates a session row (§54.3), which is
  a write to the reader's own private store and nothing else. It never writes a
  work, a rating, or an interaction that any other reader or the operator can see.
- **§16.1a's ordering contract applies after the blend, identically.** §16.4's
  diversity budget and §43's ordering run on the cut list exactly as they would
  on the uncut one — cutting first would let the budget select what the diversity
  rules then never see.

### 54.7 Acceptance

- A reader with no selector receives the same works as `GET /discovery`, in the
  same order.
- A mood session returns only works carrying that mood, and every returned work
  names the mood that selected it (§50's `reason` field).
- A mood the taxonomy does not carry is refused by name, and the response lists
  the moods it does carry.
- A 20-minute session returns a prefix of the blended ranking, and
  `truncated_at` names the cut index while `estimated_minutes` names the budget
  used.
- Two renders of one session with no intervening writes return identical lists.
- A work with no duration estimate appears in the queue, marked
  `duration_unknown`, rather than being dropped.
- A session with no reading-speed observation states that the default rate was
  used.
- A reader watching a WIP receives exactly one notification when it completes,
  and the watch is no longer active afterwards.
- Watching an already-complete work notifies immediately.
- A withdrawn watch produces no notification.
- An unauthenticated request is refused with 401 on every route in this section.
- No row written by this section is visible to another reader, to the operator's
  economy dashboard (§53), or in any §20.3 author-multiplier input.

### 54.8 What this section deliberately does not do

- **No new ranking algorithm.** The blend is §16.1a's. A concierge-specific
  ranker would be a second source of ordering truth (§54.1).
- **No collaborative filtering on sessions.** "Readers who asked for comfort also
  read" is instance-level aggregation of private intent, and §0.3 plus §52's
  leakage rules are the reason not to. The operator gets no count of it either.
- **No mood inference.** Only moods the reader chose (§36.11) or an author
  assigned (§15.8). Inferring "you probably want catharsis" from reading history
  is a prediction about a person's interior life derived from private data, and
  this section declines to do it.
- **No "surprise me".** §16.10 already owns surprise, and folding it in here
  would give one selector two incompatible meanings.
- **No session sharing.** Two readers cannot share a concierge queue in v1; the
  session is an instruction to the ranker, not an artefact.

---

## 55 Curator-submitted source adapters

> **Implementation note (2026-10-03).** **Path A (declarative YAML) shipped**, tag
> `v0.55-source-adapters`; **Path B (WASM) is specified and not built**, gated by
> §55.6. Plan: `docs/plans/m45-23-curator-adapters.md`.
>
> | Concern | Where |
> |---|---|
> | Migration | `migrations/*/0113_*` — `extension_submissions`, `adapter_reviews` |
> | TL3 gate (§55.2), 3-reviewer threshold (§19.4) | `crates/db/src/source_adapters.rs` |
> | Manifest + category types, DeclarativeAdapter | `crates/scrapers/src/source_manifest.rs`, `declarative.rs` |
> | HTTP surface | `crates/app/src/routes/source_adapters.rs` |
> | §55.5 automated check | `crates/scrapers/src/declarative_check.rs` |
> | §55.6 gate enforcement | `crates/app/tests/wasm_gate.rs` + `scripts/check-wasm-gate.py` |
>
> Migration `0113` was renumbered once during planning: M45-22's plan claimed it too,
> and M45-22 took `0114`.

Gaps review, tracked as M45-23.

§11.1 defines the adapter abstraction, §11.5 the safe fetcher, §11.6 the
credential vault, §11.8 runtime health, §21.1–§21.5 the extension machinery,
§19.4 the quorum thresholds and §24.14 the crawling posture. This section adds
the thing none of those provide: **a way for a TL3 curator to submit one, and a
decision about how much code that submission is allowed to contain.**

**What §21.1–§21.5 have, and do not have.** `crates/domain/src/extension.rs`
provides `ExtensionState`, `Capability` (storage, work read, webhook, job) and
`MemoryTier`, and `grant_is_subset` enforces that a grant cannot exceed the
manifest. There is **no `Manifest` struct and no `Category` enum** — §21.1's field
list and §21.2's category list are prose. So this section's work is partly
turning that prose into types, which is a prerequisite rather than an extra: a
submission has to be a value before it can be validated, reviewed and stored.
`Capability` also has no network or credential variant, and §55 needs both.

### 55.1 The decision, stated before the machinery

Two shapes are supported, and the split is the whole design:

| | **§55.3 Declarative** | **§55.4 WASM** |
|---|---|---|
| Submitted | YAML: URLs and CSS selectors | A compiled module |
| The curator runs | Nothing | Untrusted code |
| The sandbox is | The parser itself | `wasmi` + host API |
| Quorum reads | The YAML, directly | Source, and a compiled hash |
| JS-rendered sources | No | Yes |
| Review cost | Low — a steward can read selectors | High |

**A declarative adapter has no sandbox to escape from, because it is not code.**
That is not a stylistic preference. It is the reason Path A can ship to a young
instance while Path B cannot, and the reason §55.4's rules exist at all: Path B's
entire security story rests on the domain lockdown in §55.4.1 being airtight,
which is a property of an implementation that does not exist yet.

So the declarative path is the **complete** v1 feature and the WASM path is
specified alongside it but gated (§55.6). The declarative path covers the
sources that need only a URL pattern and selectors — of the porting backlog's 11
adapters, 8 are pure `URL + CSS selector` (ao3, chyoa, efiction, ffnet, ficbook,
royalroad, syosetu, xenforo).

**It does not cover the other three, and the spec says which and why**, because
pretending otherwise would make Path A look like it is the whole feature when it
is the majority of it:

| Adapter | What it needs | Why selectors are not enough |
|---|---|---|
| `scribblehub` | `Wall::Solver` | Metadata and chapter list come from a JSON API; the prose pages are behind a challenge. Reading them is what `§11.5` forbids us from circumventing, and the solver is not a selector. |
| `ffnet` | `Wall::Solver` | Same shape, different wall. |
| `pawchive` | Credential-gated | A Patreon-backed archive: access is a paid account, not a public page. |

These are not hypothetical gaps and they are not all solved by Path B. A solver
is §11.5's anti-circumvention boundary, and adding a WASM host call that drives a
browser would put a paid third-party service inside the sandbox. **This section
declines that**: JS-rendered sources are reachable in v1 only where the site also
serves a plain JSON endpoint, which is why `scribblehub` reads its metadata that
way today.

### 55.2 What a curator submits, and what gets them

**Submission requires TL3.** §19.14 already sets this bar for canonical
curation and §19.2 defines TL3 as reviewed trusted contributor. An adapter is a
claim about a third party's site *and* a thing that will fetch on this instance's
address, so it is held to the governance bar rather than the participation bar
§19.14 sets for ordinary signals. Like both of §19.14's, this one is not
configurable: §0.3 makes trust non-purchasable.

**Submission is not deployment.** The path is §21.5's, unchanged:

```text
submitted → automated checks → permission review → security review
→ independent quorum approval → published
```

§19.4's "extension approval: three reviewers with permission-review expertise"
applies, and this section adds nothing to lower it.

### 55.3 Declarative adapters

A manifest (§21.1's fields) plus a `source:` block:

```yaml
id: example-archive
version: 1
category: source_adapters
entrypoint: source.yaml
required_host_api_version: 1
permissions: [network, credentials_read]
network_allowlist: [example-archive.org]
license: CC0-1.0
pricing: free

source:
  source_id: example-archive
  name: Example Archive
  base_url: https://example-archive.org
  robots_txt: respect
  rate_limit_per_second: 2
  work_pattern: "/works/{id}"
  chapter_pattern: "/works/{id}/chapters/{num}"
  selectors:
    title: "h1.work-title"
    author: ".byline a"
    summary: ".summary blockquote"
    body: ".chapter-content"
    tags: ".tags li"
    word_count: ".stats .words"
    date_published: "meta[property='article:published_time']"
  pagination:
    type: next_link
    selector: "a[rel='next']"
  auth:
    type: none            # none | cookie_login | api_key | oauth
    login_url: null
```

**The curator submits data and the host interprets it.** No Rust, no WASM, no
script. Every URL an adapter can reach is a pattern over its declared
`base_url`; every byte it parses arrives through the same `SafeFetcher` §11.5
already mandates for compiled adapters, so SSRF refusal, robots compliance and
per-domain pacing are inherited by construction rather than reimplemented.

That inheritance is the reason to build Path A on this codebase rather than
beside it. `crates/scrapers/src/safety.rs` already holds `validate_url`,
`SafeFetcher::new(allowed_hosts, policy)`, robots enforcement and
`FixtureFetcher`. A declarative adapter that could bypass them would be a second
set of weaker guards, and the whole argument for Path A would be that it is safe.

**An unparseable selector is a submission error, not a runtime failure.** Every
selector compiles at submission time. A manifest that will throw on first fetch
has a defect a steward can see by reading five lines, and it is refused before it
enters the queue rather than discovered by a reader's import.

### 55.4 WASM adapters

A module implementing §11.1's `SourceAdapter`, run in `wasmi` (§21.4's choice)
with fuel metering, the §21.4 memory tiers, output limits and host-call limits.
It opens no socket of its own. Network access is only through these host calls:

| Call | Bounded by |
|---|---|
| `host.http_get(url, headers)` | §55.4.1's domain lockdown, §11.5's fetcher |
| `host.parse_html(html, selector)` | the selector's own output limit |
| `host.sleep(ms)` | the wall-clock limit; a sleep is fuel, not a pause |
| `host.log(msg)` | the log-length limit |

`host.sleep` is listed because its absence is how a rate-limit claim gets faked:
a module that cannot ask for time cannot be *forced* to yield it, so the host's
pacing in §11.5 has to apply to the module's own pacing requests.

#### 55.4.1 The domain lockdown is the security model

A module that can reach `169.254.169.254` reads cloud credentials; one that can
reach `127.0.0.1:5432` reads this instance's database. §11.5 rejects these
addresses for adapters, and the same refusal applies to the WASM host API.

**§11.5's guards are two functions, and using only one of them is a silent
hole.** `safety::validate_url` checks the *syntactic* shape — scheme, length,
port — and resolves nothing, so it accepts `http://169.254.169.254` without
complaint. `safety::resolve_public` holds the address rules and is `async`
because it resolves. So:

- **At submission**, everything checkable without a request: scheme, literal
  addresses against `is_forbidden_ip`, local hostnames against
  `is_local_hostname`, and the allowlist shape. This is what §55.3's `compile`
  does, and a manifest pointing at the metadata service is refused there.
- **At fetch**, the resolved case: `SafeFetcher` calls `resolve_public` before
  every connection and re-checks every redirect.

The remaining rules apply to both paths:

- **The allowlist is declared at submission and enforced at the socket.** The
  check is in the host's fetch path, not in the sandbox and not in the module. A
  guard the module can decline to call is not a guard.
- **Resolution happens once, and the address that was validated is the address
  that is connected to.** This is §11.5's DNS-rebinding rule, and it is the
  reason a hostname allowlist is not sufficient on its own.
- **Every redirect is re-validated against the allowlist.** A permitted host that
  redirects to a private address is refused, and the refusal names the redirect.
- **A refused request is a refusal, not a retry.** An adapter cannot turn a
  refusal into persistence by asking again.

#### 55.4.2 Credentials are injected, never revealed

§11.6's vault holds the credential; the module never receives it. It receives a
session cookie or a bearer token, scoped to the declared `base_url`, and the
host attaches them — so a malicious adapter can *use* a credential and cannot
*exfiltrate* one. §11.6's "avoid forwarding credentials to unrelated origins"
is enforced against the same allowlist, not against the module's intentions.

#### 55.4.3 Output is validated before it is stored

The module's return value is parsed into §4.3's work and chapter shapes by the
host. A module returning a string is a schema violation, not a work. A
submission-phase fuzz that feeds recorded hostile HTML and checks for panics,
non-termination and schema violations runs before security review, because a
reviewer reading source is a poor substitute for a machine finding the crash.

#### 55.4.4 Rate limits are the host's to enforce, not the module's

A module *declares* a rate; the host *applies* it. §11.5's rules — the source's
published `Crawl-delay`, the one-request-per-second floor, the operator's
`Disallow` override — hold for both paths identically. A module cannot request a
faster pace, and a declarative manifest's `rate_limit_per_second` is an upper
bound the host may lower, never a floor the host honours as requested.

#### 55.4.5 Provenance: adapter incidents are not bad themes

A theme that renders badly is a bug. An adapter that exfiltrates credentials, or
ignores a source's stated wishes, is an incident with a blast radius this
instance can measure.

- **Disabling is one action and it is instance-wide.** §19.5's emergency actions
  already include disabling an extension and pausing an unsafe importer; an
  adapter is both, and §55.5's audit entry records who did it and why.
- **The blast radius is reportable.** Readers whose credentials were used by the
  adapter are notified, because §11.6's vault holds real accounts on real sites
  and "we disabled something" is not an answer to "was my password used".
- **Responsibility follows trust, not code.** The submitting curator is
  accountable under §19.6's sanctions; the operator of the instance is
  accountable for the crawling it permitted, which is §24.14's posture already
  and is why §55.2's ToS declaration is reviewed rather than collected.

### 55.5 The automated check, and what a reviewer actually sees

Every submission — both paths — runs the same pre-review gate:

- Fetch three known works from the source (§11.7's discipline: a claim of
  support is evidence or it is nothing).
- Validate the output against §4.3's shapes.
- Verify robots compliance and pacing behaviour.
- Produce a report: pass/fail, sample parsed output, resource usage.

**The report is what makes quorum review meaningful.** Reviewers see the
manifest, the report, and the sample parses. For a declarative adapter that is
the entire artifact — and a non-technical steward can read a CSS selector. For a
WASM adapter it is source plus a compiled hash, which is a harder review, and
§55.4.6 says so rather than pretending otherwise.

### 55.6 WASM is gated, and the gate is not a version number

`wasmi` is not a dependency of this workspace today, and §21.4 names it as the
intended choice rather than an adopted one. So the WASM path is specified,
tracked, and **not built until the declarative path is in production and the
§55.4.1 lockdown has been written and attacked.**

The gate is deliberately not "after enough time". It is: the sandbox exists, the
lockdown has a test that proves a private address is refused, and a second
reviewer has read it. Shipping a WASM path with an unproven lockdown would make
every other §21 guarantee conditional on one unexamined function.

### 55.7 Invariants

- **A curator's adapter cannot do what §11.5 forbids a compiled adapter to do.**
  The two paths differ in what the curator writes, not in what the instance will
  permit. There is no "trusted curator" exemption anywhere in this section.
- **No adapter sees the database.** Both paths return data through the same
  import path, and neither constructs a connection.
- **Submission confers nothing.** An adapter is inert until published, and
  published is a quorum act (§55.2).
- **A submission cannot widen its own allowlist.** The declared
  `network_allowlist` is fixed at submission; changing it is a new version
  through the whole workflow.
- **Support is counted from verified adapters only** (§11.7, §11.16), never from
  submissions.
- **An adapter's ToS declaration is reviewed, not collected.** §55.4.5.

### 55.8 Acceptance

- A declarative manifest parses, compiles every selector, and fetches and parses
  a work end to end through `SafeFetcher`.
- A manifest naming a private, loopback, or link-local address is refused at
  submission.
- A manifest whose selector fails to compile is refused, naming the selector.
- A declarative adapter and the equivalent compiled adapter return the same work
  for the same fixture.
- A submitted adapter serves no reader traffic before publication.
- A curator below TL3 is refused, and the refusal names the bar.
- Quorum approval requires three permission-review reviewers (§19.4).
- An adapter incident disables the adapter instance-wide, writes an audit entry
  with a reason (§19.5), and reports which readers' credentials were involved.
- A declarative manifest cannot raise its own rate above the host's applied
  rate.
- No `wasmi` dependency exists while §55.6's gate is unmet.

---

## 56 WIP adoption, closure notes, and lineage

Gaps review C4. A work whose author stopped is the archive's most common failure, and
today §8.8 *reports* the fact (`active | slow | dormant | concluded`) while leaving the
reader and the adopting author with nothing to act on. This section supplies the action.

Three clauses, in the order they matter. The first is a promise; the second is a mechanism;
the third is a prohibition.

### 56.1 An adoption offer is an ask, never a transfer

A work marked `abandoned` (§8.2) may be offered for adoption. An adopting author takes on
*authorship of the next chapter*; they never take ownership of the original author's work.

- **Ownership does not move.** `works.owner_pseud_id` is unchanged by adoption, permanently
  and irreversibly. The adopting pseud is recorded as a *contributor* on subsequent
  revisions, never as an owner.
- The original author may withdraw an adoption offer at any time, with no notice period.
- Adoption requires the adopting pseud to hold the trust level that publishing requires
  (§19.4). Adoption is a publishing act and is gated identically. **This tree has no publish
  route and no named level to borrow** — `trust_levels` is `(account, level, computed_at,
  basis)` with no seed, and `Tier` is a *reading* tier — so the bar is configured as
  `[adoption] min_trust_level` (default `2`, one above the level a freshly registered account
  starts at). The comparison lives in `domain::wip_adoption::may_adopt`, the refusal reports
  **both** the bar and the caller's level, and an operator who moves the bar sees the change in
  the answer rather than in a silence.
- Only `abandoned` is offerable. `in_progress` is a work still being written, `hiatus` is an
  author who means to come back, and `complete` has nothing to continue; all three answer
  `NOT_ABANDONED` with the field named. (Measured: the first test cut covered only `complete`,
  and the mutation that let `in_progress` through survived it.)
- One **open** offer per work, and a second offer may follow a withdrawn one. The mechanism is
  the partial unique index `(work_id) WHERE status = 'open'`, not a check in the handler: a
  plain unique index would forbid the author changing their mind twice.
- An offer belongs to the work's owner. A reader who is not the owner gets the same `404` an
  absent work gets, because confirming the existence of somebody else's unlisted WIP is the
  thing a refusal must not do.

### 56.2 Closure notes are first-class and credited

When an author concludes a work — whether completing it or marking it `abandoned` — they
may publish a **closure note**: a short statement of what happened to the story and why.

- The note is **versioned with the work**, not with the author, and is revision-restorable
  like any other revision (§8.5).
- The note is credited: its author pseudonym is shown, and a closure note earns the same
  credit as a chapter. It is not "metadata". **Deferred in this build, by name:** nothing in
  this tree awards per-chapter credit either, so "the same credit as a chapter" would be a
  number with nothing to be equal to. The note is stored with its author (`M45-28`), the
  economy is the missing half, and the acceptance bullet below is unmet until it lands.
- **A closure note is optional and never a precondition.** A work may conclude with no
  note. This is stated because the obvious failure is a publish flow that refuses to
  conclude a work until the author has written a note, which turns a courtesy into a tax.
- A closure note may be edited by its author afterwards; each edit is a new revision.

### 56.3 Lineage is a fact about revisions, not a story about people

When a work changes hands, who wrote what is a question the archive must answer exactly.

- Every revision records `created_by_pseud_id`, and lineage is *derived* from it — never
  hand-written, and there is no "lineage" field an author can fill in. The tables are `revisions`
  joined to `units` (0122 renamed `chapter_revisions` and `chapters`; §5's vocabulary is the
  current one, and this section's wording about "chapters" is about the act, not the table).
- When those tables are absent from an instance's schema, the door answers
  `{contributors: [], available: false, reason}` rather than a `500` about a missing relation.
  A schema that cannot be read is a fact about the instance, and a reader can render it.
- A work's reader-facing contributor list is ordered by **first contribution**, so an
  adopting author does not leapfrog the person who wrote chapter one.
- **Lineage never affects ranking, credits, awards or trust.** §8.8 says derived activity
  status is information and never a penalty; the same rule governs who contributed.
  A work adopted by a stranger is the same work, and the adopting author's contributions
  earn exactly what the original author's did.

### 56.4 What this deliberately does not do

- **Automatic abandonment is the `M45-76` exception.** This section originally said
  nothing marks a work `abandoned` without the author or an operator doing it. Since
  2026-11-24, a published non-complete work with no story activity for
  `[works].auto_abandon_after_months` (default 4) is marked `abandoned` by the sweep,
  with `completion_source = 'sweep'`, and a later story update returns it to
  `in_progress`. See `docs/spec-amendments/automatic-work-lifecycle.md`. §8.8's derived
  `dormant` remains a reading, not a state change.
- **No transfer of ownership, ever.** See 56.1. There is no route that can move
  `owner_pseud_id` because of adoption.
- **No paywall on the archive.** An adopting author is not compensated by a share of
  anything; §0.3 and the standing rule against bought trust.
- **No lineage ranking.** See 56.3.

### Acceptance

- Adopting a work does not change `works.owner_pseud_id`, and the test asserts the column
  value before and after.
- An author can withdraw an open adoption offer, and the offer is then not listable.
- Adoption is refused below the publishing trust level, and the refusal names the bar.
- A work with `completion = 'complete'` cannot be adopted.
- A work may conclude with **no** closure note; the conclude path succeeds without one.
- A closure note's author is shown, and it earns credit equal to a chapter. **(Unmet in this
  build: the note is credited to its author, the economy that would pay a chapter does not exist
  yet — see 56.2. Recorded as unmet rather than ticked.)**
- An offer on a work that is `in_progress` or `hiatus` is refused, naming `NOT_ABANDONED`.
- A second offer after a withdrawal succeeds, and two open offers on one work cannot coexist.
- The contributor door answers `available: false` with a reason on a schema without `revisions`,
  and ordered-by-first-contribution on one with them.
- Editing a closure note creates a new revision; restoring it creates another.
- The contributor list is ordered by first contribution, so an adopter is not first for a
  work they joined after chapter one.
- Two works adopted by the same pseud rank identically in search and recommendations,
  which is what 56.3's "lineage never affects ranking" means in a test.

### Prior art already in the schema

`works.completion` already carries `abandoned` and `hiatus` (§8.2), and
`works.owner_pseud_id` already belongs to the *pseud* (ADR 0003, §8's "pseud switching does
not change ownership"). 56.1 follows from the schema rather than adding to it.

---

## 57 Continuing, and the honest shape of "coming back"

§9.3 already stores progress: `work_or_library_item_id`, `chapter_id`,
`content_revision`, `paragraph_anchor`, `position_fraction`, `device_id`. Nothing
*reads* it. A reader who closed a chapter and came back is asked to find it again,
which is the cheapest possible way to lose them.

This section adds the surfaces that make a returning reader oriented, and it is
deliberately narrow: **seven features, all of which read data that already exists
or that the reader already created.**

### 57.1 Continue Reading is the first thing on the home page

- One banner, above the feed, showing the most recent work, the chapter, and a
  progress fraction. It appears only when there is something to continue.
- **Progress is a fraction of the work, not of the chapter.** "Chapter 4 of 19"
  is the honest form when a work has nineteen chapters; a percentage of the last
  chapter is a number that resets to zero every time a reader finishes one, which
  is the opposite of what "continue" means.
- When several devices disagree (§9.3), the banner shows the most recent and
  offers the choice rather than picking silently.
- **The banner is dismissible and stays dismissed.** A reader who knows what they
  are doing does not need a card about it on every page.
- A signed-out visitor never sees it. There is no reader to continue.

### 57.2 Length is on the card, because it decides the click

A reader chooses a work in under two seconds, and length is a primary input to
that choice.

- Every work card shows `word_count` and an estimated reading time.
- **The estimate is `word_count / 250` and is labelled an estimate.** The divisor
  is a constant in `Config` (§38.1), not a number in a template, and the label
  says "about N min" rather than "N min" — a reading time presented as exact is a
  measurement nobody took.
- **Per-chapter length in the table of contents**, from `chapter_revisions.word_count`,
  so a reader can tell a 500-word interlude from a 15k monster before committing.
  This is the same number rendered one level deeper, not a new feature.
- **A rating ceiling can suppress the estimate**, exactly as it suppresses the body:
  a length is a teaser. An estimate computed over text the reader may not see is a
  number derived from content the server just refused to serve.

### 57.3 Completion status is on the card

Readers avoid abandoned works, and being surprised by one is worse than not
recommending it.

- A badge for each of `works.completion`'s values (§8.2): `complete`, `in_progress`,
  `hiatus`, `abandoned`.
- **The badge is the work's real state; the provenance is on the badge.** §8.8's derived
  activity status (`dormant`) is *not* rendered as an abandonment badge. Since `M45-76`,
  a `completion='abandoned'` row may have been written by the automatic sweep rather than
  the author; when `completion_source = 'sweep'`, the badge says `Abandoned · no update in
  N months` (the configured `N`), never "the author abandoned it". An author-declared
  `abandoned` keeps the plain badge. This preserves the original prohibition — do not
  present an inference as the author's decision — while allowing the state to be automatic
  and reversible.
- An `abandoned` badge never carries a reason. The author may not have given one,
  and inventing one would be worse than silence.

### 57.4 "Did not finish" is a first-class status

- A reader marks a work DNF, optionally with a **private** reason. The reason is
  never public, never aggregated, and never shown to the author.
- **DNF suppresses future recommendations.** §16.10's surprise-me mode and
  meaningful opt-out treat DNF as the strongest negative signal a reader can give,
  and it survives a taste-profile recompute (§16.2) rather than being rebuilt.
- DNF is **private by construction and reversible.** Deleting it restores
  eligibility. There is no public count of DNFs on a work, because a public DNF count
  is a quality judgement on the author published by readers, and §12's positivity
  rules and feedback-drought rules (§19.15) are both about not doing that.
- The author's statistics (§57.9) may show a *rate* to the author alone, labelled as
  reader-side, and never as a verdict.

### 57.5 Recommendations carry their reason, and it is the real one

§16.1 already defines `reason` fields. Nothing renders them.

- Every recommendation states why it is here, in the reader's terms: "because you
  bookmarked *Stars Fall Softly*", "more in Harry Potter", "complete, under 20k".
- **The reason is computed from the signal that produced the recommendation.** It is
  not a template chosen after ranking. A "because you read X" line attached to a
  recommendation that had nothing to do with X is worse than no line, and it is the
  failure this clause exists to prevent.
- **A recommendation with no derivable reason is not shown.** Surfacing an unexplained
  item is how a recommendation feed starts to feel like noise.

### 57.6 "Surprise me" is §16.10's surprise-me mode, and it says so

- One control on Discover that requests recommendations outside the reader's profile,
  which is §16.10's existing clause rather than a new mechanism.
- **The diversity budget (§16.4) still applies inside it.** Surprise-me relaxes the
  weighting; it does not suspend the rules that keep an instance from becoming
  monothematic. A "surprise" that is six works of the same ship is not a surprise.
- A floor below which nothing is returned, so it cannot serve a work the reader
  cannot access or a work below the instance's quality floor.

### 57.7 "New in your fandoms" is a time window on an existing join

- Recent publications filtered to the fandoms the reader has bookmarked.
- **The window is in `Config` and defaults to 30 days.** A hard-coded window is a
  number that goes stale (§38.1).
- **It is empty rather than absent when the reader has no fandoms.** An empty section
  teaches a reader something; a missing one is ambiguous.
- "New" means *first published or newly updated within the window*, and the label
  says which — a work updated three years ago and surfaced here is not "new".

### 57.8 What this section deliberately does not do

- **No streak counter.** §9.7 has the infrastructure and a streak is a
  well-understood retention mechanic, but it rewards daily return over a good
  session, and it manufactures guilt on the days a reader does not read. A reader
  who opens the site to check one thing should not be told they have a broken
  streak. Not built; not planned.
- **No reading-time self-calibration.** A timed 200-word passage is a good idea and
  it is also a modal that interrupts the first session to improve a number nobody
  asked for. The 250 WPM constant with an honest "about" label does the job.
- **No inline content-warning filtering.** §46's server-enforced content filters
  stand; a per-reader hide-list is a separate mechanism with its own failure modes
  (a hidden warning is a hidden warning) and deserves its own section.
- **No email digest.** A scheduled job, an SMTP dependency and a subscription
  surface for a retention gain that the in-app surfaces (§54's concierge) should be
  measured against first.

### 57.9 Acceptance

- The banner shows work, chapter and progress, and appears only with something to
  continue; a signed-out visitor sees none.
- Progress is a fraction of the **work**, and a test asserts that finishing a chapter
  does not reset it to zero.
- Dismissing the banner keeps it dismissed on the next visit.
- Every work card shows a word count and an estimate labelled "about"; the divisor
  is read from `Config` and changing it changes the rendered estimate.
- The TOC carries per-chapter length.
- A rating ceiling suppresses the estimate, and the test asserts the estimate is
  **absent**, not merely hidden by CSS.
- Each of the four completion values renders its own badge, and `hiatus` is visually
  distinct from `abandoned`.
- **A `dormant` derived status never renders as an `abandoned` badge.** The test
  drives activity through the derivation and asserts the badge does not appear.
- DNF suppresses recommendations, survives a taste recompute, and deleting it
  restores eligibility.
- A DNF reason is never present in any API response for another reader.
- Every rendered recommendation has a reason, and the reason test asserts the reason
  is derived from the signal rather than matching a template list.
- Surprise-me returns nothing below the quality floor, and still respects §16.4.
- "New in your fandoms" is empty rather than absent with no fandoms, and states
  whether an item is new or updated.

### Prior art in the schema

`reading_progress` (§9.3) is the whole of 57.1. `chapter_revisions.word_count`
(§4.3) is the whole of 57.2. `works.completion` (§8.2) is the whole of 57.3.
§16.1's `reason` is the whole of 57.5 and §16.10's surprise-me is the whole of
57.6. **The only new state this section introduces is DNF**, which is a per-reader
status in the same shape as the rating it sits beside.

## 58 Supply: keystone authors, droughts, and the routing record

M45-25. The platform's supply problem is not "too few works" — the catalogue holds 141,317
rows — but "too little conversation around the works a few people already love". This
section specifies the three pieces that make that visible and addressable: which authors
carry the catalogue, which of their works have readership and no feedback, and how a reader
who wants to give feedback is routed to one of them.

**Supply never touches ranking.** Nothing here feeds `TagWeights`, a sort order, a percentile
or a recommendation slot's score. It reports and it routes; §12's positivity rules govern
what any of it may say in public, and §16.16's gravity is a different mechanism with a
different dial.

### 58.1 A keystone author is computed, never chosen

An author is a **keystone** when both hold:

- they have at least `min_works` engaged works (default 2), where "engaged" means the
  catalogue row carries an endorsement count above zero; and
- the mean **within-source percentile** of those works is at least `min_pct` (default 0.75).

The percentile is §16's catalogue rule, not a new one: rank among the engaged rows *of the
work's own source*, `pct_raw = (rank - 0.5) / n`, then shrink toward 0.5 by `n / (n + 10)`.
A mean of these is comparable across sources; a mean of raw endorsement counts is not, and
would make every keystone author a SpaceBattles author.

An operator may **raise** a keystone and never lower one: the `admin_taste_profile` weights
whose `dimension_key` is `author:<key>` are summed, clamped to at most 0.25, and added to the
mean percentile. The floor is enforced twice, and deliberately: the table's own
`CHECK (weight >= 0.0)` is what stops a stored weight from lowering a keystone, and the
arithmetic floors at zero as well, so the invariant survives a schema change that relaxes
the check. When that table is empty the term is `0.0` and is *reported* as
`0.0` — an absent preference is not a silent default, because a reader of the output cannot
tell the two apart otherwise.

### 58.2 A drought is conversation debt, and an empty corpus refuses

A work is **in drought** when it carries endorsement and no conversation. Conversation is a
`comments` row on the work plus a `work_ratings` row for it.

**When the corpus holds no conversation at all, the report is `measured: false`, carries the
reason, and lists no authors.** It does not list every engaged work as "in drought": that is
arithmetically true and operationally meaningless, and it is the same refusal shape
`?sort=velocity` uses when a second snapshot does not exist yet. The first comment on a live
instance is what turns this report on.

There is no public per-work drought count and no author-facing verdict. §57.4's rule for DNF
counts applies unchanged: a public drought number is a quality judgement on the author
published by readers.

### 58.3 Routing is opt-in, and the record is the row

A reader asks for one work to read and comment on. The instance chooses: the keystone author
with the highest score that still has a work this reader has not been routed before, then the
least-routed of that author's works, then the most endorsed. Ties resolve by work id so two
calls in a row agree.

- **A routing is idempotent per (account, work).** The same reader is never routed the same
  work twice, and a repeated request moves to the next work rather than duplicating.
- **The row is never deleted.** Completion sets `completed_at`; an abandoned routing stays as
  evidence that the reader was asked.
- **Erasure rekeys it, and the rekey is per row.** §51 requires erasure to reach every column that
  identifies a person; §58.3 requires the row to survive. Both hold because `account_id` is `NOT
  NULL` and is replaced with `erased:<row id>` — unique, so two severed routings cannot be joined to
  each other, because a shared placeholder is a pseudonym and a pseudonym that links rows is still
  personal data. `UNIQUE (account_id, work_id)` is unchanged and still admits one live routing per
  reader per work. As built in `M45-58` (`Treatment::Rekey`).
- **Opt-in is per request, not per account.** Nothing is routed by the instance acting alone:
  a reader who never asks is never on a list.

### 58.4 Patronage pays through the existing ledger

Completion grants `PATRONAGE_BP` (500 basis points, i.e. 5.00 credits) to the reader, through
`economy::post_transaction` with type `Grant` and the idempotency key `supply-route:<id>`.

- **No second ledger.** A supply-specific balance would be a second definition of what a
  credit is, and §53 is the one place that is defined.
- **Completing twice pays once**, and the second call reports the first transaction rather
  than an error.
- Patronage is a reward for giving feedback, **not** a purchase and not a bid: it buys no
  placement, no priority and no visibility, and §12.6's separation of payment from reach
  applies.

### 58.6 The welcome rota: a first comment is a promise with a deadline

**Measured on the live instance, 2026-11-02:** `comments` holds **0** rows; **397** works carry
`status = 'complete'`, **1,247** carry likes, and the two sets have an overlap of **0**. A rule of
"finished *and* endorsed" would therefore route nothing for as long as the instance is starved of
conversation — which is exactly the condition the rota exists to end. The candidate rule is
`(likes > 0 OR status = 'complete') AND work_id IS NOT NULL`: endorsed **or** finished.

The rota is the supply surface's answer to drought (§58.2) that acts instead of reporting. It
gives one reader one work that has never been commented on, and asks for one comment within a
deadline.

- **The promise is made to a pseud, not an account.** A comment carries
  `comments.author_pseud`, so a welcome owed to an account could be closed by nobody. A session
  with no active pseud is refused on the field `pseud`.
- **One open welcome per reader, one per author, one per work.** Taking a welcome twice returns
  the first with `taken: "already-open"` rather than banking a second. A named author is never
  asked for twice; a work with no author text is exempt from that rule, so the clause that a work
  is only ever promised once cannot be masked by it.
- **Seventy-two hours, stored not computed.** `due_at` is written at assignment for the same
  reason §58.3 writes `completed_at`: a deadline recomputed from a constant at read time is a
  deadline that changes when the constant does.
- **The rota closes on the comment, not on the button.** Completion looks for a `comments` row on
  the work by that pseud with `created_at >= assigned_at`. Without one it answers `completed:
  false` with a reason naming the work, and nothing is written. A comment that predates the
  assignment is not evidence — the reader was asked after it existed.
- **A deleted comment is not a conversation.** Both rules read `deleted_at IS NULL`. Found on
  the live instance while proving the rota by hand: the probe's comment was removed through the
  real door (`delete_comment` soft-deletes), still counted, and the work stayed excluded from the
  rota for good — and the same reader could have closed a welcome with a comment they deleted.
- **The doors answer, they do not refuse.** An ineligible reader gets `200` with
  `assignment: null` and a reason, the shape `supply.rs` established for a result that is not an
  error. `404` is reserved for a welcome that belongs to somebody else.
- **The report is operator-only** and is the same refusal shape as §58.2: when the corpus cannot
  measure a drought it says so in words instead of listing every engaged work.
- **No second faucet.** §58.4 already pays `PATRONAGE_BP` for feedback; a welcome-specific bonus
  would pay the same act twice.

### 58.5 Acceptance

- A keystone list computed on a fixture with a 4-row source and a 400-row source ranks by the
  shrunk within-source percentile, and the test asserts the small source cannot win on the
  same raw percentile.
- `min_works = 2` excludes the author with one work, and the test names the author it excluded.
- An operator weight of `-0.4` on a keystone changes no score, and the test reads the bonus
  field to prove it was clamped rather than dropped.
- A corpus with zero comments and zero ratings reports `measured: false` with a reason and
  no authors.
- A reader asking twice receives two different works, and the second routing row names the
  first as the reason it moved on.
- Completing a routing twice leaves one `credit_entries` row for it.
- A work carrying a comment is never offered, and the test names the work it excluded.
- Two readers never hold the same work; one author is never asked for twice; a reader holds one
  open welcome at a time and a second claim returns the first rather than taking a second.
- Completion without a comment answers `completed: false` with a reason naming the work, and a
  comment older than the assignment does not close it.
- The due date is 72 hours after the assignment, asserted **literally** — comparing it against the
  constant that produces it is a tautology, and the mutation to 48 hours passed that form.
- The reader doors answer `401` anonymously, the report answers `404` to a non-operator, and the
  module carries the sidebar entry that makes the surface reachable.

## Guest access, trust levels and self-governance (adopted 2026-10-16)

The owner's 2026-10-16 request is specified per site in `docs/ROADMAP-guest-trust-governance.md`, against the estate standard
`secondbrain/10-Projects/2026-10-16-guest-access-trust-and-self-governance.md` (items GS-1…GS-5, each configurable). This repo's deltas, firewalls and order of work are
in that file; it is the place to start, not this pointer.


**Amendment — Ultimate Fanfiction Site (2026-10-17):** `docs/spec-amendments/ultimate-fanfiction-site.md` designates Darkhold as the base for the Ultimate Fanfiction Site (ficnexus = ingestion/search module, kindred = recommendation/taste module). See `~/secondbrain/10-Projects/ultimate-fanfiction-site-spec.md`.

## 59 The module host (M65): a small core, and every surface as a switchable module

**Measured before writing this (2026-11-01):** `crates/app/src/routes/` holds **82 modules**,
`server.rs` mounts **79** of them across **90 merge sites**, `config.rs` is **6,160 lines** with
**49 top-level sections**, and `/api/v1/extensions` **already exists** — `marketplace.rs` serves a
third-party extension catalogue with `GET /extensions`, `GET /extensions/{slug}`, grant/revoke and
`extension_submissions` behind it (migration 0113).

That collision is why this section uses a different noun. In this product an **extension** is an
installable third-party package (§6.3, Milestone 15: manifests, grants, reviews, webhooks). A
**module** is a compiled-in surface of the server itself. `AppError::ModuleUnavailable` and
`MODULE_UNAVAILABLE` already meant exactly that, and `works.rs` already answered
`ModuleUnavailable { module: "taste" }` when a surface was off — so §59 fills a vocabulary the
tree had and a mechanism it did not.

### 59.1 Compiled in, not loaded

A module is Rust code in the binary plus a row in the registry. There is no `dlopen`, no ABI, no
second process, no untrusted code. Third-party loading stays Milestone 15's problem, and it will
be a *producer* of these rows, not a parallel system.

The reason is not conservatism. A plugin ABI in a `tokio` server costs a boundary that leaks
panics, blocking calls and unwinding; and what an operator actually asked for — a small core, and
every surface individually switchable per instance and per user — needs **a registry and a
refusal**, not a loader.

### 59.2 The core is what cannot be switched off

The core is `meta`, `health`, `auth`, `settings`, `openapi`, the request plumbing (rate limiting,
static assets, CORS, request ids), the database layer, and the host itself, plus the module
catalogue (a page must be able to ask why it is empty). Everything else — including surfaces an
instance could not usefully run without, like `works` and `search` — is a module whose compiled
default is **on**. That asymmetry is deliberate: a surface that can be disabled is a surface whose
absence gets tested, and the core stays small enough to audit in one sitting.

Every row carries:

| field | meaning |
|---|---|
| `id` | lower snake case, stable, what config, the API and the CLI speak |
| `default_on` | whether a fresh instance runs it; **true for every module that exists today** |
| `stability` | `stable`, `beta`, `experimental`, `planned` — a `planned` row has no routes |
| `toggle` | `fixed` (never switchable: safety surfaces), `operator`, `per_user` |
| `requires` | ids that must also be on |
| `milestone`, `spec` | provenance, so a disabled surface explains itself |
| `nav` | the navigation entries it contributes (§6.3 slots) |

### 59.3 Resolution: instance, then user, and never widening

```text
compiled default  →  darkhold.toml [modules]  →  account override  →  resolved
```

- `[modules] disabled = ["quiz"]`, `enabled = [...]`, `allow_user_overrides = true` (default).
- An unknown id is a **startup error naming the nearest registered id**. A `fixed` id in either
  list is refused quoting §59.4. An id in both lists is refused, because a file that says two
  things about one module has no reader that can obey both. A `planned` id in `enabled` is refused
  naming its milestone. A `requires` that will not be enabled is refused naming both.
- A user preference can **narrow** an instance decision and never widen it: enabling what the
  instance disabled is not a state that exists, and the API reports `refused: "instance"` rather
  than storing a preference nobody honours.
- `allow_user_overrides = false` removes the user layer entirely and the write route refuses,
  naming the key. A key with no reader is a comment an operator believes is a control.

### 59.4 Safety surfaces are fixed, and the list is short on purpose

`moderation`, `erasure`, `privacy`, `account_permissions`, `admin`, `health`, `auth`, `settings`,
`meta`, `openapi`, `retention_settle`, `reader_body_copies`, `imports` and `jobs` are
`toggle: fixed`. They are not features; they are the promises an instance makes. Everything else
— including `search`, `economy`, `supply`, `draw` — is switchable, because an instance that cannot
turn off its own slot machine is not configurable, it is decorated.

### 59.5 A disabled module is absent, and says which one it is

`404` with `MODULE_UNAVAILABLE` and the module's id in the message — the existing error, not a new
code. 404 rather than 403 because the surface is not refused, it is **absent**: a client should not
go hunting a permission it will never be granted, and a crawler should not index a page that is one
config line from existing.

The gate is a layer on the module's whole router, mounted once in `server.rs`. Two properties are
asserted rather than assumed: the refusal is **per module** (a neighbour still answers in the same
test) and **not unconditional** (the same route answers `401` once the module is on).

### 59.6 Per-user state is a table, not a blob

`module_user_state (account_id, module_id, enabled, updated_at)`, one row per account per module a
reader has actually changed, no row meaning "inherit". Keyed on the **account**, not the pseud: a
reader who switches `arena` off once expects it off, and a per-pseud matrix of toggles is a
settings page nobody finishes. §46's rule applies — per-domain tables, never JSON blobs — and the
table's `account_id` needs a snapshot-policy decision (§11.16) like every other identity column.

### 59.7 The planned catalogue is registered, not implied

Every surface the roadmap has thought about and not built is a row with `stability: planned`,
`default_on: false`, no routes, and the milestone that owns it. They appear in `dh module list` and
in `/api/v1/modules`, and enabling one is **refused by name**:

```text
$ dh module check --config darkhold.toml
[modules] enabled names `home.hidden_gems`, which is planned (M64-12) and has no routes.
Enabling it would be claiming a feature this build does not have; building it is M64-12's job,
not a flag's.
```

A flag cannot compile a feature, and a catalogue that lists only what ships is how a roadmap
silently loses items. This is the same rule §0.3 applies to explanations: the absent thing says
what it is missing.

**As built (`2026-11-02`).** The registry's own header claimed that
`m59_extensions::every_route_module_is_registered` fails when a mounted surface has no row. **That
test did not exist**: `grep -rn every_route_module_is_registered crates/` found the sentence and
nothing else, so a surface could be mounted outside the mechanism and nothing would say so. The gate
now exists (`crates/app/tests/module_registry.rs`, 5 tests) and reads `server.rs` as text, because
the agreement under test is between two files:

- every `module_mount` id is in `CORE` or is a `Stability::Stable` row;
- every `Stable` row is mounted — a row for a surface nothing mounts advertises a feature that does
  not exist;
- a `Planned` row is **never** `default_on` and **never** `Toggle::Fixed`, so it can be turned on
  once built and is not offered to readers before then;
- the counts (`97` mount sites, `79` stable rows, `23` planned rows) are pinned, so a parser that
  stops matching fails instead of passing vacuously.

Two rules the first draft of the gate got wrong, both worth keeping: a module may legitimately be
mounted at several prefixes (`roadmap` three times, `monetization` three), so duplicate mount ids are
the design and not a fault; and the 23 dotted rows (`story.similar`, `home.trending`, …) are planned
slots, so "every row is mounted" would have deleted true rows to satisfy a false rule.

### 59.8 What an operator gets

- `dh module list [--enabled|--disabled|--planned] [--json]` — asks `/api/v1/modules`, and says so
  when it falls back to this build's compiled registry.
- `dh module show <id>` — one surface in full: state, toggle, dependencies, milestone, slots.
- `dh module check --config <path>` — the startup validation, without a server.
- `GET /api/v1/modules` — the public catalogue: id, name, summary, state, stability, toggle, nav.
  Not the operator's reasoning.
- `PATCH /api/v1/modules/{id}` — a reader's own override, `per_user` rows only.

### 59.10 Relevance decides the default, and the catalogue is generated

Two questions, one rule each.

**What is on for a fresh instance.** Every registry row carries `relevance` (0..10) and
`default_on`. A row that exists is 10 and on; a row that is **opt-in by design** is 4 and off, and
the list is short enough to name: `arena` (a calibration game), `quiz` (onboarding only), `tasting`
(an experimental sampler), `concierge` (an assistant answering on the instance's behalf),
`narration` (needs a speech engine on the host), `vanguard` (a role that means nothing until it is
granted). Nothing load-bearing is near the line: `works`, `search`, `catalogue`, `library`,
`reading` and `browse` are on, and a test asserts it — a formula that can switch off the catalogue
is a bug in the policy, not a leaner default.

**What is worth building next.** Every idea the project has had and not built is a registry row
with `stability: planned`, `default_on: false`, no routes, and a `relevance` that orders the queue:

| term | value |
|---|---|
| it has a `requirements.csv` row (work already agreed) | +4 |
| a spec amendment specifies it | +3 |
| an idea sweep or a design argues it | +2 |
| the 100-idea reader audit lists it | +1 |
| a vault note first typed it | +1 |
| named by title in this spec | +2 |
| appears in three or more sources | +1 |
| needs a third party or an external client (bot, mobile, desktop, OPDS, browser extension) | −2 |
| needs a model or heavy compute | −1 |
| the source hedges (maybe / someday / later) | −1 |

An idea is **never** enabled by its relevance, because a flag cannot compile a feature. Relevance
orders work; `stability` decides whether a switch exists. Enabling a planned row is refused by name,
quoting the documents it came from.

**The catalogue is generated**, not hand-listed, because the ideas live in eight places
(`docs/requirements.csv`, four brainstorms, three designs, thirteen spec amendments, the 100-idea
audit, named vault notes, and a superseded derived list) and a hand-kept list is a list somebody
stops updating the week they are busy. `scripts/ideas_catalogue.py` reads them and writes
`crates/domain/src/modules/ideas.rs` and `docs/ideas-catalogue.json`;
`the_idea_catalogue_matches_its_json` fails when the two disagree, so a hand edit that drops a row
is caught without regenerating.

Two extraction rules earned their place on the first run, which produced 375 rows that were mostly
furniture — "4 Acceptance", "Config", "Storage" — and sorted "5 Acceptance" above the brainstorm it
came from:

- **A spec amendment or a design is one idea** (its title). Its internal headings are its sections.
- **A brainstorm is a list of ideas**, so its `###` headings are the rows, and its `##` tier
  headings are not.

The script prints what it read, how many rows came from each source, and which built surfaces it
left off, so a run is auditable without opening the generated file.

Four sources are read as *idea lists* and the rest are not: a session note's headings are its
narration ("State at handoff", "Three decisions I made"), a requirements row keeps its own id
(`M63-12`, not a slug of its sentence), and a heading needs two word-ish tokens to count — the
audit's table has one-word cells that are attributes of a row, not items. Each of those rules was
paid for by reading a deployed payload that was 18 rows longer than it should have been.

### 59.12 The account layer narrows, and cannot do anything else

`module_user_state (account_id, module_id, enabled, updated_at)`, one row per account per module the
reader has **actually changed**. No row means inherit. `PATCH /api/v1/modules/{id}` is the only
write, and it can only narrow:

| request | effect |
|---|---|
| `{"enabled": false}` | writes a row; this reader no longer reaches the surface |
| `{"enabled": true}` | **deletes** the row; the instance's decision applies again — which may still be off |

Four rules the code enforces, each because the obvious alternative is a lie:

1. **Only a `per_user` row is the reader's to change.** An `operator` or `fixed` row answers
   `403 MODULE_NOT_USER_TOGGLEABLE` naming who decides (`operator`, `instance`). A `404` would say
   the surface does not exist, which sends the reader hunting for a settings page that will never
   appear.
2. **A planned row answers `422`**, because the request is well formed and the row has no routes —
   the objection is about work that does not exist yet, not about permission.
3. **The gate decides on the toggle, not on the row.** A row that exists for an `operator` surface —
   written by a migration, an older build or a mistaken administrator — silences nothing, and the
   catalogue does not report the surface as gone for that caller. `enabled_for_caller` uses the same
   test the gate uses, because two copies of one rule is how a page and a route come to disagree.
4. **A failed read fails open.** If the per-user lookup errors, the request continues and the failure
   is logged: a transient database error must not turn a surface into a `404` that reads as "this
   feature was removed".

The cost is one indexed primary-key read per request to a `per_user` surface, and only when the
request carries a session. The cache that would skip it — an instance-wide "does anyone hold an
override" flag — is deliberately not built (M65-09): it saves a row read and adds an invalidation
problem at startup, on write, and across processes.

### 59.11 The instance layer can re-enable an opt-in surface

`[modules] enabled = ["quiz", "arena"]` turns an opt-in-by-default surface back on for one instance,
and `the_same_route_is_not_a_404_when_the_surface_is_on` drives exactly that. This is what makes the
opt-in list safe to apply: a fresh instance is lean, and an instance that already has readers using
`arena` keeps it with one line, declared in the file rather than implied by a default.

### 59.9 Acceptance

1. `cargo test -p darkhold-app --test m65_module_host` green: a disabled module answers `404`
   `MODULE_UNAVAILABLE` naming itself; the same route answers `401` when enabled; neighbours are
   unaffected; the catalogue is core; an unregistered mount fails the build's own test; a `fixed`
   id and a typo both refuse with their reasons.
2. `cargo test -p darkhold-domain --lib modules` green (10 tests: uniqueness, defaults, resolution,
   the four refusals, the suggestion).
3. On a live instance, `[modules] disabled = ["quiz"]` makes `/api/v1/quiz/works` answer `404`
   `MODULE_UNAVAILABLE` naming `quiz`, and removing the line answers `401` — the difference between
   the two statuses is the whole proof.
4. `dh module check` refuses `moderation` and `quizz`, and accepts a valid file, with exit 0/2/2.

## 60 Finisher signals: say what was finished, never what was not

Gaps review C5. The archive knows `works.completion` on every work and it knows when every revision
landed; what it has never done is tell an author that they finish things. The review asks for two
signals and one rule, and the rule is the part that decides the shape of the payload:

> Show update cadence ("updates about every two weeks") and completion history ("finished 9 of 10
> works"), with a Finisher badge. **Positive framing only; never label non-finishers.** Authors can
> optionally enable completion pledges through existing reserve/capture escrow. **Off by default** —
> "update pls" pressure is considered rude.

### 60.1 The payload carries counts, not verdicts

- Completion history is `finished` (`completion = 'complete'`) and `concluded` (`complete` +
  `abandoned`). **`in_progress` and `hiatus` are neither**: a work being written is not a verdict,
  and counting it would make every productive author look like they finish a small fraction of their
  output.
- The sentence is `"finished 9 of 10 concluded works"` — the review's own example. It is built in
  `domain::finishers::summary`, and the words `abandoned`, `unfinished`, `incomplete`, `failed`,
  `stalled` and `gave up` are a named list (`NEGATIVE_WORDS`) that the sentence must not contain.
- **No field is named for what was not finished.** `History` has `finished` and `concluded` and no
  third field; a top-level `abandoned` count is a label, and a label is the thing the rule forbids.
  The route test asserts the absence of those keys against the JSON that goes out, not against the
  function that built it.
- An author with nothing concluded gets a sentence — `"no concluded works yet"` — rather than a ratio
  of `0 of 0`.

### 60.2 Cadence can be unmeasurable, and says so

- Cadence is the **median gap in whole days** between the days on which a work gained a revision.
  Days, not seconds: "about every two weeks" is a claim about days, and a second-granular claim is
  precision nobody asked for.
- A work whose revisions all landed on one day has **no cadence**: that is the shape of an import,
  and a median over a single day would report the import's rhythm as the author's. The answer is
  `{"measurable": false, "reason": …}` with a `200`, not an error — the same shape §58.2 uses for a
  drought that cannot be measured.
- **An author's cadence is the median of their works' cadences**, never the median over pooled days:
  pooling measures the gap *between* two works as if it were an update interval, so a work begun a
  year later drags the number. The `samples` field says how many works the answer rests on.
- The sample is capped (`CADENCE_SAMPLE = 20` works); a median of twenty is not a different answer
  from a median of seventy, and the cap keeps the door off a full scan.
- When `revisions` is absent from an instance's schema the answer is unmeasured with a reason
  (M63-33), never a `500`.

### 60.3 The surface ships off

Per the review, `finishers` has `default_on: false` and `relevance: 3`, and it is `Toggle::Operator`.
A default configuration answers `404 MODULE_UNAVAILABLE`; an operator writes
`[modules] enabled = ["finishers"]`. The route test asserts both halves, because "off by default" is
one line in a registry table and the line is the easiest thing in this section to lose.

### 60.4 What this deliberately does not do

- **No stored badge.** A badge is a threshold, a threshold is a policy, and the review gives no
  number. The surface states what was finished; a badge is a `WHERE finished >= N` over the same
  counts when someone decides N.
- **No completion pledges in this build.** The review points at "existing reserve/capture escrow",
  and `credit_holds` is the nearest thing — but it is keyed by `job_id` and `capture_hold` post no
  ledger entry, so a pledge built on it would *look* like it held credits and would not. A pledge
  needs a balance check, a ledger leg each way and a defined sink for a burned promise, which is the
  economy's work. Recorded here rather than faked there.
- **No per-work "unfinished" state anywhere public.** Not for works, not for authors, not in a
  tooltip.

### Acceptance

- Finished counts `complete` only, and concluded counts `complete` + `abandoned`; a test includes
  `in_progress` and `hiatus` rows and asserts both numbers ignore them.
- The signal payload contains none of `NEGATIVE_WORDS` and no top-level key named for an unfinished
  work — asserted on the serialised JSON.
- A work whose revisions landed on one day answers `measurable: false` with a reason, and a work
  spanning two days answers the gap in days.
- An author's cadence is the median of their works' medians, with `samples` naming how many works it
  rests on.
- An instance without `revisions` answers unmeasured, never `500`.
- With a default configuration both doors answer `404 MODULE_UNAVAILABLE`, and enabling the module in
  `[modules] enabled` answers `200`.

## 61 Cross-language supply: fund a translation, and report the gap honestly

Adopted 2026-11-02 (M45-30). The gaps review's C6 asks for three things in one sentence: *taste-score
foreign works (tags map across languages; stylometry partially transfers), then fund translation
bounties with author permission.* Two of those three are not what this section builds, and saying
which is the point of writing it down.

### 61.1 The report is a count, and the transfer half is a refusal

`GET /api/v1/translations/supply` answers with the languages this instance holds:

```json
{
  "by_language": { "en": 58042 },
  "total": 58042,
  "unrepresented": ["pt", "es", "fr", "ru", "zh", "ja", "ko", "id"],
  "transfer": { "available": false, "missing": ["stylometry", "tag backfill (M63-32)"] }
}
```

- Counting is by **primary subtag**, lowercased: `pt-BR`, `pt-br` and `pt` are one bucket. A report
  that splits Brazilian from European Portuguese before it holds either is a report about tags rather
  than about readers.
- A tag that is not a language (`""`, `"12"`, a sentence) is counted as `unknown` rather than dropped,
  so `total` always equals the number of works.
- `unrepresented` is computed, not hard-coded prose: it names the languages C6 cares about that the
  instance has **nothing** in.
- `transfer.missing` names the two measured gaps. `grep -rln stylometr crates/` finds a catalogue
  string and nothing else, and `work_tags` is not backfilled (M63-32). A cross-language taste score
  over that would be a number with no signal behind it, so the door refuses in words and returns
  `available: false` — never a plausible `0.5`.

### 61.2 Funding is gated by §40.2, before any money

`POST /api/v1/works/{id}/translation-bounty` with `{ "target_language", "amount" }` writes a row in
the existing `bounties` table with `job_kind = 'translation'` and terms naming the work, its own
language and the target. It does not invent a second funding path: `create_bounty` is §20.3's.

The gate is the work's `translation` statement, read through §40's model:

| statement | outcome |
|---|---|
| `yes` | funds, if the balance covers the amount |
| `ask` | **refused** — the author must answer first; funding now would spend their silence |
| `no` | refused, naming `no` |
| `unstated` | refused, naming `unstated` |

`unstated` refuses because C6 says *author permission required*, and §40's default is the restrictive
reading. Two more refusals: an empty or unusable language tag (`target_language`), and a
non-positive amount (`amount` — a bounty is a promise of credits).

**The order is the rule: permission before money.** A refusal that named a balance first would tell a
patron to top up for something the author has forbidden, so the statement is read first and the
balance second. The balance check exists because a bounty from an account that cannot pay is a promise
the archive would have to break; the refusal names both numbers.

### 61.3 §40.2's enforcement sentence is now true

§40.2 already said *the translation pipeline (M17) checks `translation` before a request is created*.
Measured on 2026-11-02, `POST /works/{id}/translations` created the job without ever reading the
statement: the sentence was a spec claim with nothing behind it. It now refuses on the field
`translation`, with a different sentence per statement, and `ask` refuses with the honest reason —
this build does not create a request it cannot get an answer to.

Permission statements and lineage edges were **already built** (`GET`/`PUT /works/{id}/permissions`,
`GET`/`POST /works/{id}/lineage`, `derivative_lineage.kind = 'translation'`), so this section adds no
table and no migration. Three milestones in a row have needed none; the schema is richer than the
review assumed.

### 61.4 What is deliberately not here

- **Taste-scoring foreign works.** Refused in the payload, §61.1.
- **Claiming and paying a bounty.** `create_bounty` writes `state = 'open'` with
  `escrow_transaction = 'pending'`; settlement is §20.3's flow, and this row funds rather than pays.
- **The `ask` workflow.** There is no permission-request queue in this tree, so `ask` refuses with
  that as the stated reason instead of silently creating an unanswerable request.
- **Language detection.** `works.language` is declared by the importer; a detector is a different
  feature with its own false-positive story.


## Jobs (shared service — ADR 0048)

Today darkhold's scheduled work is a documented cron install (`docs/plans/m63-13-cron-install.md`) plus queues that only advance **when a request opens
them** — the same defect gravity's scheduler handoff describes: a moderation case closes when somebody looks at the queue.

- Replace the cron install doc with `--jobs` plus `[[site.jobs]]` declarations; the document becomes generated, not maintained.
- Give kinds to the work that currently waits for a request: moderation case sweep, retention/expiry, media hashing, anomaly detection.
- **Gate (A3)**: a job runs with no HTTP request made, and a failed handler leaves `last_error` plus a non-zero exit so the timer turns red.

## Shared capability adoption (rows 410–413, 2026-11-11 audit)

Audit: `secondbrain/10-Projects/polaris-extraction-candidates.md`. Ledger rows: 410 activity counts, 411 trust ladder, 412 typed votes + filter
expressions, 413 user lists beyond gravity. Every row is adoption-and-deletion: the donor already ships the mechanism, so the work here is to delete this
member's own copy and import the shared one — never to write a second implementation beside it.
- **410 activity counts** — adopt as the estate's liveness number: `d1/d7/d30/d180` over `accounts.last_seen` minus suspended accounts. This is
  also the number ledger 390's census could never answer.
- **411 trust ladder** — this member is the **donor**: `accounts/{id}/trust` and the admin overrides become the shared arithmetic, with the rungs kept
  here as data.
- **412 typed votes** — the natural home. Ratings today are one scalar; vote kinds (`like`, `off-topic`, `low-quality`, `spoiler`, `nsfw`) give the
  reader a feed filter and give the taste graph a vocabulary better than a star rating. Gate: excluding `spoiler`-voted works drops the listing count by
  exactly the number voting so.
- **413 user lists** — reading lists are the obvious consumer of gravity's §13.2 implementation; import it, do not write a `reading_lists` table.
