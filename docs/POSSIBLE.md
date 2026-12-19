# POSSIBLE — the Darkhold specification past Milestone 4

**No build reads this file.** It is the half of the specification that sits past the
Milestone 4 reader: the pre-split Milestone 5–20 sections of `docs/spec.md` (moved out of
that file on 2026-12-19 as §10–§27 *of the pre-split numbering* — these numbers do not
collide with `docs/spec/NN-*.md`, which come from the vault master's §1–27), plus a pointer
to the sections that did not move.

- For §28–§61 (`Final Completion Checklist` through `Cross-language supply`) read
  `docs/spec/28-*.md` … `docs/spec/61-*.md`: they stay in `docs/spec.md` because the
  split gate (`scripts/split-spec.py`) derives them from there.
- For §1–§27 as the project cites them (thesis, architecture, reading, privacy, …) read
  `docs/spec/00-index.md`.
- New design that is not yet committed to the plan goes here, not into `docs/spec.md`.

---

# 10. Milestone 5: Jobs, Storage, Cache Boundaries, and Secret Management

Settle import storage and credential architecture before implementing website adapters.

## 10.1 Job model

```text
queued → running → succeeded
running → retry_wait → queued
running → failed
queued/running → canceled
```

Fields include `kind`, `owner_account_id`, `owner_pseud_id`, `resource_class`, `priority_class`, `payload`, `idempotency_key`, `attempt_count`, `run_after`, `lease_owner`, `lease_expires_at`, `progress`, `error_code`.

Batch jobs contain durable child-job references and resumable enumeration cursors.

## 10.2 Worker behavior

Transactional job claims, leases and renewal, backoff for transient errors, bounded attempts, abandoned-job recovery, cancellation between safe checkpoints, idempotent handlers. Delivery is at least once.

## 10.3 Storage

Generated or content-addressed storage keys, never user-supplied paths. Temporary upload directory, atomic finalization, checksums, logical and physical storage accounting, quotas, reference-aware orphan cleanup, disk-pressure warnings, safe path resolution, extraction limits.

Define whether quotas charge logical ownership or physical bytes. Users must not infer another user's holdings from quota discounts.

## 10.4 Revision cache and physical deduplication

Separate:

1. **Authorized user snapshots:** durable copies referenced by private library items.
2. **Temporary fetch cache:** reusable bytes under documented scope and expiry.
3. **Approved public preservation corpus:** content explicitly authorized for public archival use.

Which of these a fetched body may occupy is the instance's decision rather than the importer's: §11.15 states it once, and an instance set to `aggregate` produces none of the three — metadata is stored and the body is never fetched.

Cache keys include source identity, source revision or validated fingerprint, adapter extraction version, and security scope.

Rules:

- Credentialed fetches are private-scoped by default.
- A checksum is not an authorization credential.
- Blob lookup by arbitrary hash is not a public API.
- Deduplication does not expose whether another user has a work.
- Cache reuse does not bypass current source-access policy.
- A shared byte store does not automatically create a shared search corpus.
- Retained cache entries expire independently of user-owned snapshots.
- Deletion removes references and eventually collects unreferenced blobs.
- Public preservation is an explicit workflow, never a side effect.

## 10.5 Secret encryption

Provide authenticated encryption for recoverable integration secrets. Use a reviewed AEAD implementation (such as AES-256-GCM) with unique nonces, authenticated context binding, versioned ciphertext, key identifiers, key rotation, keys stored outside the database, backup and recovery documentation.

Encryption at rest does not protect against a fully compromised running server. State that limitation. Jobs store secret references, not plaintext.

## Acceptance

- Worker death does not lose jobs.
- Parallel workers do not publish or charge twice.
- Low disk produces actionable errors.
- Traversal and archive-bomb attempts fail safely.
- Errors are redacted.
- Cross-user cache reuse cannot bypass authorization.
- Credential ciphertext cannot be decrypted without the configured key material.
- Cache eviction does not delete a referenced snapshot.

---

# 11. Milestone 6: Imports, Credentials, Batches, Watches, Preservation, and Cross-posting

Priority 2 (maximize fiction) is centered here.

## 11.1 Adapter abstraction

```rust
trait SourceAdapter {
    fn identify(&self, url: &Url) -> Option<SourceKey>;
    async fn fetch_metadata(&self, request: ImportRequest) -> Result<SourceMetadata, ImportError>;
    async fn fetch_chapter(&self, chapter: SourceChapter) -> Result<ImportedChapter, ImportError>;
}
```

Optional capability interfaces for bibliography enumeration, update checking, source authentication, conditional requests, source-specific revision identifiers, and cross-posting.

Capability absence must be visible. Adapters use the shared safe fetcher.

**The transport is handed in, never held.** An adapter receives its fetcher for the call it is making (`preview`, `fetch_chapters`, `fetch_chapter`) and constructs, owns and configures no client of its own: no transport field, no constructor taking an endpoint or a timeout, no route to a host its `hosts()` does not name.

This is a requirement rather than a style preference, because the alternative fails quietly. An adapter that built its own client would still compile, still satisfy the trait and still pass its own parser tests, while bypassing every guard in §11.5 — SSRF refusal, robots compliance, per-domain pacing, credential handling — and nothing in review would show it, because the bypass sits inside a call that looks ordinary. Handing the fetcher in makes those guards unreachable by construction rather than by discipline.

It is also what makes §11.7's fixtures possible. `preview_from_html` and `chapters_from_html` parse a recorded page with no transport in sight, so a parser test is an offline test and stays one.

## 11.2 Destinations

Explicit choice:

- Private library.
- Own draft.
- Republication with permission.
- Approved preservation batch, for authorized operators.

Default URL imports to private library. A source login demonstrates access, not permission to republish.

## 11.3 Entry points

- Paste-a-URL box on home and library pages.
- `/library/imports/new`.
- File upload.
- Command-palette action.
- Drag-to-bookmarks-bar bookmarklet.
- PWA share target where supported.
- Clipboard paste of raw text.
- Drag-and-drop text selection.

The bookmarklet transfers only the selected page URL, does not scrape cookies or content, opens Darkhold's confirmation screen, never imports through state-changing GET, and warns about source URLs containing private tokens.

Prefer transient client-side transfer and immediate URL cleanup for sensitive URLs. Redact importer entry URLs from access logs.

## 11.4 Workflow

```text
URL/file/text → source detection → source status and authentication check
→ metadata preview → destination selection → confirmation → queued import
→ chapter fetching → sanitation → duplicate/update review → completed library item
```

## 11.5 Safe fetching

Reject unsupported schemes, loopback, link-local, private-network, and metadata-service targets. Validate every redirect. Address DNS rebinding. Limit bytes, time, redirects, decompression, concurrency. Strip or proxy unsafe embedded resources. Avoid forwarding credentials to unrelated origins. Respect source rate limits. Redact credential material.

A source credential does not justify an SSRF exception. Trusted administrative integrations that need internal destinations use separate explicitly configured capabilities.

Do not implement CAPTCHA, paywall, or access-control circumvention.

### Rate limits come from the source, and the floor is one request a second

"Respect source rate limits" means the source's published number, not one chosen here. For every host an import reads:

- Fetch that host's `robots.txt` and read it as the source's own statement of how it wants to be read. Its `Crawl-delay` sets the minimum gap between requests to that host. Adapter-declared intervals are a fallback, not an override: the operator of a server knows what it can take, and a number in this repository is a guess that goes stale.
- Honor `Disallow` as a refusal, not a warning. A path the source forbids is not fetched, and an import that needs it reports the restriction rather than a parse failure. Matching is the de-facto standard's: `*` and trailing `$` supported, most-specific rule wins, `Allow` breaks a tie, and a group naming our product token applies ahead of the `*` group. The token is our `User-Agent`'s leading word (`Darkhold`). **An instance operator may switch this off** — see below.
- Use **one request per second** when no delay is published. "No information" must not be read as "no limit", and absence is not permission to go faster. One second is also the floor for a host whose published delay is shorter or unreadable, so a malformed directive can never become a faster pace.
- Treat a `404` or `410` for `robots.txt` as a site with no restrictions. Treat any other failure to read it as rules unknown: proceed at the default pace, and record the condition against the source's health rather than refusing a reader's import over a file that is temporarily broken.
- Read it once per host per import run, and cache it for a bounded interval when a process outlives one run.

This is enforced inside the shared fetcher, for the same reason the address checks are: an adapter that could opt out of pacing would make the rule advisory. An import is resumable, so a slow import is a cost the reader can wait out; an import that hammers a volunteer-run archive is a cost somebody else pays.

#### The `Disallow` override is the operator's, and it is narrow

`robots.txt` is a convention between a crawler and a host, and the operator of an instance is the party who answers for that instance's crawling. So an instance may be configured not to honour `Disallow` (`imports.honour_robots`), and it honours it by default.

The override is deliberately narrow, and each limit is a rule rather than an implementation detail:

- **It does not touch pacing.** `Crawl-delay` from the same file, and the one-second floor beneath it, are read and enforced exactly as before. A permission question and a load question arrive in one file; answering the first differently says nothing about the second. An instance that overrode the permission and then hammered the host would have converted a lost permission into a lost address.
- **It is not access-control circumvention.** This section's prohibition stands untouched. `robots.txt` states what a host wants crawled; it is not authentication, and nothing here defeats a login, an age gate, a paywall, or a challenge. A page the host's own code gates remains out of reach on every setting.
- **It is instance-wide and visible.** A per-source switch would let an override be made once and forgotten about for the source it affects, so it is a single instance-level setting that shows up in the configuration an operator reads. It is reported on the source's catalogue entry rather than being invisible in a log, so a reader on such an instance can see how it is configured.
- **Every overridden read is counted, and the first per host is logged.** An operator who switched it off has to be able to say what it cost, and a number is the smallest thing that answers that.

The reason this is a configuration value and not a build flag: it is a judgement about *whose* instance is doing the crawling. An operator may reasonably conclude that an archive which forbids the whole site while serving a public reading view did not aim its rule at a person importing one work to read privately — but that is the operator's judgement to make, on their own instance, and it must be made where it can be seen rather than assumed by a default.

## 11.6 Per-source credential vault

Support source authentication only for adapters with a documented authentication method. Prefer source-issued tokens or scoped credentials. Password or session-cookie storage requires explicit consent and adapter-specific documentation.

Vault behavior:

- Pseud-scoped by default.
- Encrypted at rest.
- Plaintext never returned by an endpoint.
- Decrypted only for the required operation, briefly.
- Default expiry of 30 days or the source's earlier expiry.
- Shorter configurable expiry.
- Immediate revocation.
- Re-consent for renewal.
- Origin-bound credential use.
- Audit events without secret contents.
- No automatic copying across pseuds.
- No credentials in job payloads, exports, logs, traces, or analytics.

Expired credentials pause affected jobs with actionable status. Do not repeatedly retry authentication failures.

```text
GET    /api/v1/source-credentials
POST   /api/v1/source-credentials
DELETE /api/v1/source-credentials/:id
POST   /api/v1/source-credentials/:id/test
```

Responses expose metadata only. Deleting a credential does not automatically delete already imported copies.

## 11.7 Initial formats and adapters

Local file import first: plain text, HTML, EPUB, DOCX, Markdown.

Then implement website adapters individually.

For each adapter:

1. Document recognized URLs.
2. Declare capabilities.
3. Add representative fixtures.
4. Implement metadata parsing.
5. Implement chapter enumeration.
6. Implement extraction.
7. Test malformed input.
8. Test updates.
9. Test authentication where supported.
10. Perform live verification when permitted.
11. Record evidence and status.

Do not promise a source count in advance. Adapter counts are an outcome of verified implementation, never a marketing claim.

## 11.8 Runtime source health

Health states: `unknown | healthy | degraded | unavailable | paused`.

Distinguish failures: source outage, rate limiting, authentication failure, parser incompatibility, policy restriction, network failure, user-specific access denial.

Rolling outcome windows, bounded retry, per-domain concurrency, circuit breakers, operator pause/resume, recovery probes, user-visible incident messages, adapter-version attribution.

Do not label a source unavailable because one user's credentials expired. Public source status omits private import volumes, credential use, and user identities.

## 11.9 Author bibliography imports and watches

Accept supported author, user, or bibliography URLs.

```text
identify bibliography → enumerate resumably → preview discovered works
→ select/filter → estimate size and limits → confirm destination
→ enqueue child imports → show per-work progress
```

Support select all or subset, exclude already imported, update existing, cancellation, resume, per-entry retry, pagination and enumeration limits, rate-limit-aware scheduling.

**Author watches:** an existing library item or explicit bookmark of an author URL can be marked as watched. The scheduler checks periodically, respecting source rate limits, and queues new works for private import with notification. Watch frequency is bounded and configurable.

Bibliography importing does not bypass permission requirements or default to republication.

## 11.10 Cross-source identity

Distinguish duplicate imports from the same source, confirmed cross-posting, different editions, translations, adaptations, similar but unrelated works.

Users may privately group their own copies without changing the public catalog. Public identity merges require evidence and review.

A unified story page may list public source editions and the viewer's own private copies. It must never expose another user's private holdings.

Merges preserve source records and provenance, do not combine private notes or ownership, do not grant access to another edition's body, are reversible, preserve redirects and decision history.

## 11.11 Preservation and archive migration batches

Support archive-migration workflows without implying affiliation.

Require authorized operator role, import manifest, source archive identity, documented permission or reviewed legal basis, original author attribution, source URLs and timestamps, destination collection, claiming and correction procedure, dry-run report, idempotent execution, duplicate review, batch rollback strategy.

Never assign imported authors to local accounts solely by matching names or email strings.

Preservation batches may initially remain private or review-only. Public release is a separate approval step.

A preservation batch captures text and metadata. Media bytes are captured only where the instance hosts media (§30.2); elsewhere the reference is preserved as a reference, so a preservation record survives the loss of its origin without this instance having mirrored anything.

Where the instance retains work bodies as references rather than copies (§11.15), a preservation batch is refused rather than run in a reduced form. Capturing text is what such an instance has decided not to do, and a batch that ran anyway as metadata-only would be the same request answered two ways depending on who asked.

## 11.11a Succession: what happens to the estate when the instance dies

An instance dying is not an edge case for a platform whose value is a body of fiction that readers
cannot replace. §11.11 covers an archive migration an operator *chooses* to run; this section covers
the one nobody chooses. It ships as `M45-39`, in phases: this clause governs the registry and the
public succession document, and names the two halves that are not built rather than implying them.

**The succession document is public, unauthenticated and cacheable.** `GET /api/v1/succession`
answers with the instance's plan: where readers should go, where a full export can be fetched, how
to reach the operator, when the plan was last confirmed, and whether it is **stale**. A document
that requires a login cannot be read by the person who needs it — someone holding a dead link,
possibly on another instance.

**Staleness is computed, never stored.** A plan carries `review_days` (30–365, default 90); the
document is stale when `now − confirmed_at` exceeds it. A stored `is_stale` flag is a fact that
becomes a lie the moment the clock moves, and nothing in a dead instance will ever move it.

**A stale plan says so.** The document reports `confirmed_at` and `stale: true` rather than
withholding itself. A reader who lands on an unverified pointer deserves to know it is unverified;
silence would be indistinguishable from an instance that never had a plan.

**An export is required for a plan to be usable.** A destination without an export URL is a
forwarding address with no way to leave — the readers who take it are trusting the destination with
the only copy. `export_url` is therefore mandatory whenever a plan is set, and its absence is a
field error rather than a default.

**Redirects are a registry, not a guess.** `succession_redirect` maps `(from_host, from_path)` to a
successor URL, so a reader or a federation peer can ask "where did this go?" and be answered, rather
than being asked to trust a heuristic on a hostname. Resolution is exact on host *and* path prefix;
no wildcard matching, because a wildcard across hosts is a redirect any operator can aim at any other
instance.

**Set and confirm are operator actions.** Both answer 404 to a non-operator, per the rule that
repeats across this tree: an endpoint whose existence is a disclosure must not answer 403.

**Not built in this phase, and named rather than implied:** *mutual backup* (two instances holding
each other's archive requires a peer protocol and a trust relationship this tree does not have) and
*ActivityPub `Move`* (an account moving between instances requires the sender's actor to sign the
announcement; `routes/federation.rs` has no actor-keyed write today). Both are recorded as open in
`docs/plans/m45-39-succession.md` with what each still needs.

## 11.12 Cross-posting to external sites

Support publishing local Darkhold works to external sites through adapters that provide cross-posting capability.

Requirements:

- Explicit user authentication with the destination site.
- Per-post confirmation with preview.
- Permission handling at the destination.
- Cross-post status tracked per work per destination.
- Adapter-specific limitations documented (some sites do not accept certain markup).
- Failed cross-posts do not affect the local work.
- Cross-post credentials use the same vault as import credentials.

Cross-posting is a manual per-work action. Automatic cross-posting of every published work is not offered; users must confirm each destination.

## 11.13 Updates

Never overwrite imported copies destructively. Create a new snapshot and preserve notes, shelves, bookmarks, ratings, and progress where mappable. Show review notices for removed, reordered, or substantially changed chapters.

## 11.14 Import result quality

§11.8 grades the **source**; this grades the **result**, and the two must not be conflated. A source that answers every request promptly while every answer is a challenge page is `healthy` by §11.8 and useless in fact. Health says whether to keep asking; quality says whether what came back is a work.

Every fetched candidate is classified before it is offered:

- **accepted** — a real title, a real author, a non-zero length.
- **rejected** — certainly not a work: an empty or placeholder title or author, or canonical filler text in a metadata field. A rejection carries its reason, and the candidate is never imported silently.
- **held** — no confident call could be made. Held for a person rather than deleted.

A zero word count is **held, not rejected**. A real work with no counted words exists, and a rule that called it junk would lose it without trace.

Norms:

- Classification is a pure function of the fetched metadata, so it is testable without a network and answers identically in the preview, the import and the update check.
- The default is *reject the obvious junk, hold the rest*: a rejected candidate is a reason shown to whoever asked, and a held one waits for a decision.
- A rejection is never an outage. One unreadable page does not trip §11.8's circuit breaker, does not mark the source degraded, and does not abandon the other candidates in the same import.
- The reason is recorded on the job's report beside the candidate's URL, so an operator sees what was refused and why rather than a count.
- Quality never overrides eligibility (§7.6). A readable, eligible work is imported whether or not it looks impressive, and an ineligible one is refused however immaculate it looks.
- An adapter may contribute source-specific evidence — a marker the site itself uses for an unposted or withdrawn work — and the shared classification remains the floor beneath it. Evidence may harden a rejection; it may not turn a rejection into an acceptance.

## 11.15 Work body retention

An instance that caches what it imports and an instance that is a catalogue of links are both complete instances, and which one this is must be the operator's decision rather than a consequence of how a work happened to arrive.

```text
Work body retention: cache | aggregate
```

- **`cache`** — the fetched body is stored on this instance and served from here. A library item is a durable snapshot (§10.4.1) referenced by that reader's copy, so the work reads here, downloads here, and reads offline. This is the default.
- **`aggregate`** — metadata, attribution, provenance and canonical links are stored; the body is never fetched into this instance's storage. A library item is a reference to the work at its origin. The work page presents the work — title, author, summary, tags, fandoms, statistics, comments, ratings — and links out for the text.

Both modes produce a real work record. Eligibility (§7.6), metadata search, tags, fandoms, characters, series, collections, challenges, ratings, comments, bookmarks, notifications and the people directory all behave identically; what differs is whether this instance holds the words.

Two values, not three, and not the words §30.2 uses. The media setting needed a third because media has a player shell to omit; text has no shell, so a third value here would be a state with no behaviour behind it. §30.2 states the reasoning in full.

The setting is the operator's, and it is stated once. It applies to the instance, never to a request, a work, an importer, an extension or a federated peer: nothing an uploader, an adapter or a peer does may raise it. An instance set to `aggregate` refuses to store a body wherever a body could arrive — a URL import, a file upload, a clipboard paste, an authorized preservation batch (§11.11), a federated announcement, or a cache fill — and every refusal names the instance's policy rather than failing as a generic error.

An operator may set retention per source family, and an override may only narrow. Caching most sources while aggregating one is expressible; the reverse on an `aggregate` instance is not, because that would restore storage the instance decided against, and the operator who wants it can change the instance setting itself, where the change is recorded. Overrides are recorded in the modlog with who set them and when.

**Neither mode degrades silently, in either direction.** On a caching instance, a body that fails to fetch is a failed import that retries and eventually reports — never a work quietly reclassified as a link, because that turns a temporary source failure into a permanent loss of something the reader asked this instance to keep. On an aggregating instance, nothing fetches a body "because it was available": a bulk import of four hundred works does not become forty gigabytes because the adapter could have managed it.

Consequences that follow from holding no body, stated so that they are decisions rather than surprises:

- **Body search covers what this instance holds.** §15.9 indexes permitted body text; an aggregated work has none to index, so it is found by title, author, tags, fandom and summary, and a body-only search cannot match it. Metadata-only and combined modes are unaffected.
- **Offline reading and exports cover what this instance holds.** An aggregated work cannot be downloaded for offline reading (§13.5) and cannot be exported (§13.1–13.3), because there are no chapter bytes to package. The action is absent or honestly disabled with the reason shown, never a download that produces a file containing a link.
- **A preservation batch is refused.** §11.11 exists to capture text, and an instance set to `aggregate` has said it does not want captured text. The refusal names the policy.
- **Quotas and storage accounting reflect it.** An aggregated library item consumes metadata, not bytes, and an operator's storage figures say so.

**What `aggregate` does not mean.** It is not a fallback, not a degraded mode, and not permission to lose the record: provenance, source URL, timestamps, attribution and availability checking (§11.13) all remain, and a source that vanishes leaves the record marked unreachable rather than deleted. It is also not a way around §11.5, §11.6 or §15.16 — the same safe fetching, credential handling and tag curation apply to whatever is fetched to build the metadata.

An instance may change the setting. Widening to `cache` does not retroactively fetch bodies for works already aggregated; that is a per-work action somebody takes, recorded, and bounded by the same source rate limits as any other import. Narrowing to `aggregate` does not delete bodies already held: an existing reader's snapshot is content this instance stored for them, and removing it is the deletion workflow (§10.4), not a policy change.

```text
GET    /api/v1/admin/retention/policy
PATCH  /api/v1/admin/retention/policy
GET    /api/v1/admin/retention/sources
PUT    /api/v1/admin/retention/sources/:sourceKey
```

| Table | Important fields |
|---|---|
| `instance_retention_policy` | body_mode, updated_by, updated_at |
| `instance_retention_source_overrides` | source_key, body_mode, updated_by, updated_at |

## Acceptance

- Repeat imports avoid accidental duplicates.
- Failed chapter fetching resumes.
- External content never becomes public automatically.
- Malicious archives cannot escape extraction storage.
- Unsupported sources excluded from support counts.
- Credentials cannot leak through redirects.
- Expiry pauses rather than loops jobs.
- Batch progress survives restart.
- Identity merging does not alter content permissions.
- Preservation dry runs do not publish anything.
- Author watches respect rate limits and can be paused.
- Cross-posting requires explicit destination authentication.
- An unreadable page is a rejected candidate carrying its reason, not a degraded source and not a lost import.
- An instance set to `aggregate` imports a work into a complete record with metadata, attribution and a canonical link, and stores no body.
- An instance set to `aggregate` refuses a body from every path that could deliver one — URL import, file upload, paste, preservation batch, federated announcement and cache fill — and each refusal names the policy.
- A body that fails to fetch on a caching instance leaves a failed, retryable import and never becomes a silent link.
- An aggregated work is found by metadata search, tags, collections and series, and is not matched by a body-only search.
- An aggregated work offers no offline download and no export, and says why instead of producing a file containing a link.
- An operator may narrow retention for one source and may not widen it on an aggregating instance.

## 11.16 Adapter porting backlog (ADR 0024)

Adapter count remains an outcome, never a claim (§11.7). The porting source
is the FicNexus-era `fanfic-scrapers` crate (107-site FanFicFare parity);
`FFF_PARITY.md` in that repository is the checklist. Porting rules:

- Each ported adapter is rewritten against this repository's safe-fetcher
  `SiteAdapter` trait — the FicNexus fetch path is never copied; only
  parsing logic is.
- Every ported adapter ships with frozen HTML fixtures (metadata, chapter
  list, chapter body, malformed input) before it is counted as supported.
- Login-requiring and adult-gated adapters port only behind the credential
  vault (§11.6) and the age gate, and record that in their fixture suite.
- Where this host cannot reach a source (Cloudflare-walled, geo-blocked),
  the adapter records `verification_status = blocked-here` and is excluded
  from support counts until live verification is possible; the user-supplied
  cookie ingestion path is the documented workaround.
- Porting lands in batches (top sources by reader demand first), tracked as
  plan rows in `docs/plans/remaining-work.md`, never as a bulk import of
  unverified parsers.

## 11.17 Metadata exchange endpoint

An instance may participate in a community metadata exchange: readers offer
extracted signals about works they hold, and receive community-curated canonical
metadata back. The two directions are independent — a client may send, receive,
or do neither. **Both sides are opt-in and independently so:** the client opts
in per instance it is configured against, and the server exposes the endpoint
only when its operator enabled it. No request shape turns on a server that did
not enable it.

```text
GET  /api/v1/exchange/version      → supported ExchangeVersion range
POST /api/v1/exchange/signals      → submit a SignalBatch
GET  /api/v1/exchange/canonical    → fetch canonical metadata for works
```

**A signal is a fact about a work.** A `WorkSignal` may carry: site identifiers,
title, author names, fandom, tag, character and relationship strings, content
rating, word and chapter counts, completion status, content hash, language,
source URL, and the extraction timestamp.

**The schema refuses everything else.** Reading history, progress, position,
reading status, ratings, notes, kudos, private library membership, pseud
linkage, draft content, source credentials, session identifiers, IP addresses and
file paths are not fields a `WorkSignal` has, so they cannot be sent by a
conforming client and a non-conforming one is rejected by name rather than having
its payload quietly trimmed. This is the §0.3 prohibition implemented as a type,
not as a request filter.

**Trust: low bar to submit, high bar to curate.** A TL1 account may submit
signals. Becoming a canonical curator requires §19.14's bar. Trust buys
authority over other people's metadata, never influence over a ranking (§0.3).

**Rate limiting** is per account and per source IP, with a default of 1000
submissions per hour, and the limit is configuration. A signal batch is
deduplicated by content hash before it is stored, so a re-import costs a
submitter nothing and creates no second record.

**The response is canonical metadata only.** `GET /canonical` returns
`CanonicalWork` values — canonical entity references with aliases, corrected
metadata, quality signals, `curated_at`, and a `review_status` naming whether the
value passed human quorum (§19.4) or is an unverified candidate. It never reveals
who submitted a signal, and it never reveals how many accounts hold a work: a
count of holders is not computable from the data the instance holds, and an
endpoint that appeared to offer one would be offering a guess.

### 11.17.1 What this section deliberately does not do

- **No credits for submission.** Metadata contribution is not paid in credits.
  This is the §19.2 credits/trust separation: a reward attached to a
  contribution is how a contribution becomes influence, and §0.3 forbids that
  purchase. Participation is opt-in and the submitter benefits directly, which is
  the only incentive it needs. It would also be a spam vector against the rate
  limit.
- **No reading data, ever.** See the schema prohibition above. There is no
  configuration that widens it, because a field that does not exist cannot be
  configured into existence.
- **No content, no excerpts.** A signal is metadata. Bodies never enter the
  exchange (§11.15 governs what the instance itself retains).
- **No automatic application of received metadata.** Canonical metadata is
  offered as a suggestion through the existing tag-proposal queue (§15.11), never
  written onto a work without the reader's acceptance.
- **No single-implementation assumption.** The protocol does not name Darkhold
  as the only implementer. A compatible third party is a legitimate peer.

---

# 12. Milestone 7: Positivity Filter and Feedback Delivery

Priority 3 (positivity-first) has its own milestone because it constrains every feedback surface.

## 12.1 Positivity model

Every comment, review, and forum reply on a work or author-facing surface passes through a classification pipeline before the author sees it:

```text
submitted → classified → held for review or auto-delivered → author-visible or hidden
```

Classifications:

- **Positive:** appreciation, encouragement, non-critical engagement.
- **Constructive critique:** identifies specific craft issues respectfully.
- **Ambiguous:** insufficient signal to classify confidently.
- **Negative/destructive:** hostility, personal attacks, gratuitous harshness, spam.

## 12.2 Classification implementation

Layered approach:

1. **Rules and heuristics** (deterministic, fast, offline): profanity signals, harassment patterns, all-caps ratios, known hostility phrases in the requesting locale.
2. **Optional AI classifier** (when configured): a plug-in provider returns a confidence score for each classification. Costs credits or subscription budget. Ollama is a supported provider.
3. **Author self-hosted rules** (advanced): authors may add per-work keyword filters.

When no AI provider is configured, classification falls back to rules and heuristics with a wider "ambiguous" band that routes more comments to moderator review.

## 12.3 Delivery rules

Based on the author's feedback preferences (Milestone 8):

- **Positive comments:** delivered directly to the author with a "positive" indicator.
- **Constructive critique:** delivered only if the author has opted in to critique; otherwise held or hidden.
- **Ambiguous:** held for community moderator review unless the author has enabled auto-delivery for ambiguous.
- **Negative/destructive:** hidden from the author, held for moderator review, and never surfaces publicly on the work page.

Public visibility of a comment on the work page follows the same rules. A negative comment is not silently allowed to appear publicly while being hidden from the author only.

## 12.4 Commenter experience

The commenter is not told their comment was classified as negative. They see:

- "Comment posted." (positive, constructive-accepted, ambiguous auto-delivered)
- "Comment held for moderator review." (ambiguous held, negative)

The commenter can edit or delete their held comment. They cannot see the classification score.

Repeated negative comments trigger rate limits and eventually account-level moderation review.

## 12.5 Quorum review of classification

When a comment is held, it enters the moderation queue. Trusted community moderators (Milestone 13) review it. A single moderator can:

- Approve for delivery.
- Reject and hide.
- Reclassify (for classifier training data).

A second moderator's confirmation is required for accounts with a pattern of held comments (repeated review or sanction).

The line between constructive and destructive is set here, by the moderator quorum, not by the author or the automated classifier.

## 12.6 Author overrides

Authors may:

- View a "held feedback" queue for their own works (opt-in, off by default). This shows only comment presence and category, not text, unless the author explicitly requests to read it.
- Whitelist trusted commenters (their comments skip classification for that author).
- Blacklist commenters (all their comments are hidden without review).
- Disable comments entirely on a work.

Authors cannot override moderator decisions to hide destructive comments from the public work page. They can only decide whether to read the content of held comments themselves.

## 12.7 Appreciation and quick reactions

Quick reactions (Milestone 9) and appreciation notes bypass the positivity filter because they are pre-classified positive. Anonymous thank-you notes go through a lighter check (spam and known-hostile-account filters).

## 12.8 Forum and community context

Forum posts, group discussions, and general community messages have their own positivity policy, weighted less strictly than direct author feedback. The default is that constructive disagreement is allowed in forum threads. Direct hostility and personal attacks are still filtered.

Forum quorum moderation applies to disputed posts.

## 12.9 Author-visible feedback view

Authors have a dedicated view separate from public work-page comments:

- Positive comments received.
- Constructive critique (if opted in).
- Aggregate reaction counts.
- Anonymous appreciation notes.
- Cheer count for WIPs.

Notifications for author feedback default to positive-only.

## 12.10 Author boundary tools

The filter (§12.1) handles the worst of reader behavior after it happens. Authors also need to set expectations before it does, and every tool here is framed as author comfort rather than reader punishment.

- **Per-work author note:** a short, prominent note the author writes — posting schedule, whether update questions are welcome, whether the work is complete. Displayed where a reader decides to comment, not buried in a settings page.
- **Per-work comment policy:** the author states that update requests, unsolicited concrit, or reader-suggested directions are not wanted. The interface says so before the reader types, and a reply that ignores a stated policy is still delivered but marked for the author, who decides — nothing is filtered silently on the author's behalf.
- **"No requests" flag on the profile:** an author-level statement that they do not take prompts, bounties or writing requests. Request surfaces (§16.9, §18.5) then exclude that author from matching and from being named as a candidate.
- **Comment throttle per work:** a per-reader-per-day limit the author sets, implemented by the same machinery as rate limiting (§3.8). Reaching it is answered with a clear explanation and a time, never a silent drop.
- **Cooling-off mode:** for a work receiving intense attention, the author may batch and slow comment delivery and notifications. The comments still arrive, in a digest, so nothing is lost and nothing is censored.
- **Pause comments entirely** on a work, reversibly, with existing comments retained and the state shown to readers.

None of these tools hides a reader's words from the author, and none is a sanction: they are the author's own boundary, applied by the author, recorded as such, and reversible at any time.

## Acceptance

- Destructive comments never appear on public work pages.
- Destructive comments never reach the author without their explicit opt-in to read held comments.
- Commenter is not told which classification their comment received.
- Rules-only mode functions without an AI provider configured.
- Moderator queue processes held comments.
- Author whitelist and blacklist take effect immediately.
- Reactions and appreciation notes bypass the filter.
- Repeated negativity from one account triggers rate limits.
- Public work-page comment visibility matches author-visible comment set (for public comments).

---

# 13. Milestone 8: Exports, Device Delivery, and Offline Reading

## 13.1 Export order

Plain text, sanitized standalone HTML, Markdown, EPUB, PDF converter, AZW3 converter, MOBI converter.

Markdown export documents which rich-text features are simplified.

For converters: discover availability at startup, build fixed arguments, no unsafe shell interpolation, enforce time/memory/output limits, disable unavailable formats with installation guidance, record converter version in verification evidence.

Format support and device-delivery support are separate claims.

## 13.2 Export behavior

Exports include title and author attribution, chapter ordering, table of contents, language, source provenance, edition/snapshot information, applicable license or permission statement, user-selected typography where supported.

Private notes excluded by default. Generated download URLs are authenticated or short-lived and scoped.

## 13.3 EPUB validation

Validate ZIP structure, MIME declaration, package metadata, navigation, chapter order, Unicode, attribution, source provenance.

## 13.4 Send-to-Kindle and device email

Optional export-delivery adapter using SMTP.

```text
add device address → verify ownership → configure approved sender if required
→ choose work and format → review privacy notice → queue export and delivery
→ show delivery status
```

Device addresses are private. Destination changes require confirmation. Rate and size limits. No arbitrary public mail relay. No untrusted user-controlled mail headers. Attachment and export limits. Bounce/failure handling. Revocation and address deletion. Explicit disclosure that the delivery provider receives content.

Use a format supported by the destination's current documented delivery workflow. "SMTP accepted" is not "arrived on device."

## 13.5 PWA

Web manifest, icons, service worker, IndexedDB schema, download manager, offline reader route, update notification, supported-platform share target.

| Data | Strategy |
|---|---|
| Versioned assets | Cache-first |
| Public dynamic data | Network/revalidation |
| Explicitly downloaded works | IndexedDB |
| Private authenticated responses | No blanket shared caching |
| Reading progress | Local first, queued synchronization |

## 13.6 Offline privacy

On logout, offer removal of local private downloads with a privacy-protective default on shared devices.

Explain that browser storage may be evicted, downloaded copies cannot always be remotely revoked, device access can expose offline content, service-worker caching is not encryption, account deletion does not guarantee deletion from disconnected devices.

## Acceptance

- Downloads open without a network.
- Missing chapters show actionable offline states.
- Interrupted downloads recover.
- Quota errors preserve existing downloads.
- IndexedDB upgrades tested.
- Private data does not cross accounts or pseuds.
- Foreground synchronization works without Background Sync.
- Device delivery cannot be used as an open relay.
- Unavailable converters honestly disabled.
- A work whose body this instance does not hold offers no offline download and no export, and says why rather than producing a file that contains a link.

---

# 14. Milestone 9: Library, Saved Views, Bookmarks, and Updates

## Routes

```text
/library
/library/imports
/library/imports/new
/library/imports/:id
/library/import-batches/:id
/library/shelves
/library/shelves/:id
/library/bookmarks
/library/downloads
/library/history
/library/reading-stats
/library/goals
/library/views
/library/views/:id
/library/source-credentials
/library/watches
```

## 14.1 Core library features

Shelves, reading statuses, private tags, bookmark notes, batch actions, source filters, update checking, duplicate review, cross-source edition grouping, storage usage, import provenance, source health, credential-expiry notices, watch management, CSV export and import of bookmarks.

Default bookmarks to private. Deleting a shelf does not delete its works.

Bookmark CSV format is documented and stable. Import handles duplicates, missing works, and permission errors gracefully.

## 14.2 Saved searches and named views

A saved view contains `name`, `versioned_query_ast`, `sort`, `scope`, `display_preferences`, `pinned`, `visibility`.

Support save current search, rename, duplicate, pin to navigation or dashboard, edit through visual filters or query syntax, delete, optional public sharing of safe public-work views.

Private-library views are private. Public view serialization must not expose private shelf IDs, notes, reading state, or hidden pseud information.

Relative filters ("updated in the last seven days") retain relative meaning. After a search-schema upgrade, migrate the AST or show an explicit repair state.

Saved views can produce RSS feeds through the same scoped token system as other private feeds.

**Saved-search alerts.** A saved view may run on a schedule and notify the
reader when new eligible works match it — "tell me when someone posts a
completed slow-burn under 20k in this fandom." The alert runs the saved query
with the reader's own permissions at run time, so a match that has become
ineligible is not reported. Results arrive in the notification stream (§23.3)
with the count and the view's name, never the works' full metadata in the
notification itself. Alerts are per-view, bounded in frequency (daily by
default), pausable, and earn no credits. They are private: nobody, including
the author of a matched work, is told that a view matched.

**Pinned searches.** A saved view may be pinned to the dashboard or sidebar, where it renders as a live widget — the first page of current results, not a link — with its own default sort. Sorts are per saved query: last updated, date published, completion date, word count, appreciation count, public bookmark count, title, author, or random; the view states its sort like any other filter.

**What a reader calls it.** The mechanism is a saved view; on screen it is a **Saved Filter**, and
the stream it produces is a **feed**. *Filter* because that is the thing the reader made — a
condition they chose and named — and *feed* because that is what it becomes: a permanent, clickable
stream they return to instead of re-typing the same search. The same object answers at four doors:
the search bar ("save this"), the sidebar and a pinned tab, the terminal (`dh rec --save <name>`),
and an RSS URL — one object, four doors, never four features.

Sharing follows the same word: a **shared Saved Filter** is a Saved Filter whose visibility is not
private, and a reader who returns to someone else's is subscribing to it, not copying it. A filter
that is shared carries its owner's name and the reason it exists, because a stream of results with
no author is a stream nobody can judge.

Vocabulary this specification does **not** use for this object: *lens* (booru jargon, adopted from a
sibling project and never used on this archive), and *recipe* (which here means the ephemeral
per-session condition in §14.2's last paragraph, and never a saved one). "Saved search", "saved
query" and "named view" all appear above and all mean the same object as Saved Filter; the
reader-facing name is the one to use in new surfaces.

## 14.3 Batch outcomes

```json
{
  "succeeded": ["..."],
  "failed": [{"id": "...", "code": "ACCESS_DENIED"}]
}
```

## Acceptance

- Public bookmark lists exclude private entries.
- Removing an item distinguishes deleting a reference from deleting a private copy.
- Source update checking respects rate limits.
- Pinned views survive refresh and pseud switching correctly.
- Shared views cannot expose private filters.
- History and statistics deletion controls work independently of library ownership.
- Watches can be paused and resumed.
- CSV import/export preserves user data without leaking cross-user information.

---

# 15. Milestone 10: Structured Taxonomy, Mood Search, Query Language, and Fuzzy Matching

## 15.1 Character assertions

```text
Character A:
  prominence = protagonist
  roles = [mentor]
  attributes = [vampire, BAMF]
```

## 15.2 Relationship assertions

```text
Participants = [A, B]
Kind = romantic
Prominence = central
Dynamics = [enemies_to_lovers]
```

Support more than two participants.

## 15.3 Typed query AST

```text
And | Or | Not | Text | Phrase | WorkField
ExistsCharacter | ExistsRelationship
TagMatch | MoodMatch | MetadataCompleteness
```

Example:

```json
{
  "and": [
    {"exists_character": {
      "character_id": "A",
      "prominence": ["protagonist"],
      "attributes_all": ["BAMF"]
    }},
    {"not": {"exists_relationship": {
      "participant_any": ["A"],
      "kind_any": ["romantic", "sexual"]
    }}}
  ]
}
```

Compile bound predicates into SQL `EXISTS` clauses. Never allow one character to satisfy another character's attributes.

## 15.4 User-facing query language

Quoted phrases, `AND`/`OR`/`NOT`, parentheses, leading `-` exclusions, fielded search, documented escaping, autocomplete and error locations.

Initial fields:

```text
title: author: fandom: character: relationship: tag: mood:
summary: body: language: status:
```

Examples:

```text
fandom:"Example Fandom" AND title:"winter"
body:"we were never alone" -tag:"major character death"
mood:comfort AND status:complete
```

Define operator precedence and implicit conjunction explicitly. Parser produces the same typed AST as the visual filter builder. Malformed syntax produces helpful errors. Never pass user query text directly as SQL.

**Query aliases.** A reader may define a macro — `myfandom:` expanding to `fandom:x fandom:y tag:z` — as a named shorthand over the same AST. Aliases are private, expand before parsing, cannot shadow the built-in fields, and are expandable in the interface so a shared search link never depends on the recipient's aliases.

### 15.4.1 Scoped sub-predicates, matching modes, and expansion

M46-05, adopting Phase 2 of `docs/plans/advanced-search-as-built.md`. Everything in
this subsection is **new mechanics** — §15.3 and §15.4 specified neither. It is
written as leaves under §15.4 rather than as a new top-level section so no
§-number moves and no cross-reference breaks.

#### 15.4.1.1 Why scoped sub-predicates exist

§15.3 requires that one character never satisfy another character's attributes, and
its example JSON already shows the shape: `attributes_all` hangs off
`exists_character`, not off a sibling term. The query language needs the same
guarantee, and it cannot get it from implicit conjunction.

`ship:"A/B" AND type:romantic` is two independent terms. `A/B` may be satisfied by
one relationship row and `type:romantic` by a different one, so the pair returns
works where A/B exists *somehow* and *something else* is romantic. A reader writing
that expects one relationship, and the result is wrong in a way that looks right.
This is measured, not hypothesised: the uncorrelated three-`EXISTS` compilation
returns 1 on a fixture (Alice protagonist, Carol vampire) where the correlated form
returns 0.

So the grammar gains a parenthesised sub-predicate whose fields bind to **one row of
one relation**:

```text
ship:(with:"Obi-Wan Kenobi" with:"Anakin Skywalker" type:romantic prominence:primary)
warning:("Major Character Death" depiction:on_page)
```

Fields inside a sub-predicate are correlated; fields outside it are not. That is the
whole rule, and it is the same rule §15.3 already states for the AST.

#### 15.4.1.2 Matching modes

```text
min_match(2, tag:"Found Family", tag:"Hurt/Comfort", tag:"Banter")
```

matches works having **at least two** of the three terms. It is a quantified
conjunction over a term list, and it exists because §15.7's filter list is conjunctive
only: there is currently no way to ask "any two of these". `min_match(0, …)` is
refused as meaningless, and `min_match(n, …)` with `n` greater than the term count
is refused as unsatisfiable, rather than silently returning nothing.

Note the relationship to `min_match`'s natural neighbour: it is **not** a synonym for
a disjunction and not a synonym for a threshold on a score. It counts *satisfied
terms*, which is why it composes with the complexity budget below — a
`min_match` over a long list is one term for budget purposes, priced by its arity.

#### 15.4.1.3 Expansion

```text
tag:"Fake Dating"+children
tag:"Fake Dating"+children^2
```

`+children` widens a taxonomy term to its descendants through the materialised
closure (migration 0104's `taxonomy_closure`); `^2` caps depth. The reader-visible
result must name the path taken — "Fake Dating → children" as a chip — because an
expansion that silently adds tags the reader did not name is indistinguishable from
a wrong result.

**Two rules that are not negotiable, both from the plan's own risk list:**

* **`implies` edges are off unless the reader asks.** A curator's bad edge would
  otherwise distort every query that touches the affected tags. `tag:X` follows
  `parent` only; `implies` requires an explicit `implies:` term, and when it is used
  the expansion chip says so.
* **Expansion is budgeted and capped.** Depth is capped by the `^n` suffix and by
  instance config; a term whose expansion exceeds the cap is an error naming the cap,
  not a truncated result. A silently truncated expansion is the worst outcome,
  because the reader cannot tell that results are missing.

#### 15.4.1.4 Values, ranges, and comparisons

```text
words:20k..100k
updated:<2y
kudos_pct(fandom):>80
```

`ValueKind` gains `Duration`, `Count`, `Percentile` and `Ref`, so a category error
stays typed rather than becoming a string comparison that silently does nothing.
Ranges are `low..high` and are half-open at the low end. `kudos_pct(<scope>)` is the
fandom-normalised form §15.10 needs and is a `Percentile` value compared with an
explicit operator, never a bare number.

**`Ref` is §15.4's query alias, not a new mechanism.** §15.4 already specifies
aliases — private, expanded before parsing, unable to shadow built-in fields,
expandable in the interface. A `Ref` value *is* that: a field's value may be an alias
name, resolved through the same alias table. The as-built plan proposed a separate
`Ref(...)` term; adopting a second mechanism beside a working one is how two
spellings of the same thing end up meaning different things, so `Ref` is the alias
table and nothing more.

#### 15.4.1.5 Complexity budget

The plan's §6 asks for "complexity budgets on the AST (max depth, terms, expansion
size) so one query can't become a denial of service", and nothing in §15 currently
provides one. Search is already rate-limited (`[rate_limits] search.burst`,
`search.per_minute`), which bounds *frequency* but not the *cost of one query*: a
single query with a deep `OR` tree and a wide `+children` expansion is one request
doing unbounded work.

So the parser and compiler enforce, on every query:

| Bound | Default | Why it exists |
|---|---|---|
| AST depth | 8 | nesting is what makes a compiled predicate exponentially wide |
| term count | 24 | the disjunctive form a reader can type by hand |
| expansion size | 200 nodes | an uncapped closure walk is a table scan wearing a disguise |
| `min_match` arity | 8 | it is a term list like any other |

Exceeding a bound is a **parse error naming the bound and the value**, never a
truncation. A truncated query returns wrong results while looking successful, which
is the same failure mode the rest of this subsection is about. The values are
instance config under §38.6.

#### 15.4.1.6 Pretty-printer and diagnostics

Chips, shareable URLs, saved views and recommendation recipes all render a query
back to the reader, so there is exactly one canonical `ast -> text` printer and every
surface uses it. The property `parse(print(ast)) == ast` is enforced by property
tests plus golden files, because a printer that does not round-trip turns a shared
link into a different query for the person who receives it.

Diagnostics are **span-based**: "unknown field `fandm`, did you mean `fandom`?" with
the offending span, so the omnibox can underline it. §15.4 already requires
"helpful errors" and "error locations"; this fixes the shape.

Saved views record a `query_version`, bumped when the grammar changes in a way that
alters meaning. Old views migrate by **AST transform**, never by re-parsing their
text, because a grammar change is exactly when re-parsing is least safe.

#### 15.4.1.7 Deliberately not in this subsection

* **Reader confirmation of author tags.** §49.2 counts reader- and
  wrangler-confirmed tags toward gravity, and migration 0105 ships
  `work_tag_votes` feeding `confidence` only. What a reader's confirmation *does*
  to an author-applied tag is still unspecified, and this subsection does not
  guess. Recorded as an open question, not a design.
* **Embeddings and inferred tags.** §47.10 and §49.9 refuse these **until §47.3's
  evaluation harness has data**, not permanently — both sections say so in those
  words. Semantic search is therefore deferred, not cancelled, and
  `work_index_policy.allow_embedding` defaults to 0 so the deferral is a database
  default rather than an intention. See ADR 0026.
* **Regex.** Dropped in favour of wildcards and `pg_trgm` fuzzy matching, per §15.5.
  Regex on entity-name fields is not adopted here: §15.5's answer is suggestions,
  not silent correction, and a registered function with a statement timeout is a
  separate decision.

## 15.5 Fuzzy matching and typo tolerance

Misspelled tags, author names, and fandom names produce "Did you mean?" suggestions rather than silent auto-correction.

Implementation:

- SQLite: trigram-based similarity or FTS5 with distance ranking.
- PostgreSQL: `pg_trgm` extension for similarity queries.
- Suggestion threshold configurable per query type.
- Never auto-execute a corrected query; the user must confirm.

Fuzzy matching applies to tag names, author handles, fandom names, and work titles in search input. It does not apply to body text (which uses exact phrase matching).

**Ephemeral "for now" filters.** Above every feed and result list the reader can pin a temporary filter — "completed works only, this session" — without editing any saved view. It is one tap, visibly labeled as temporary, and clears with the session; it never writes to a recipe or a saved query.

## 15.6 Metadata completeness

Negative filters support:

- Match declared metadata.
- Require sufficiently complete metadata.
- Include uncertain results separately.

Missing ship metadata is not proof that a story contains no ship.

## 15.7 Filters

Characters and prominence, relationships and prominence, relationship kinds and exclusions, character attributes and roles, fandom and crossovers, completion, word/chapter ranges, rating and warnings, language, dates, author, collection, series, tropes, settings, moods, content notes (worldbuilding-heavy, dialogue-driven, etc.), length histogram, public works/private library scope, read/unread, user mutes.

Bound query depth, clause count, result windows, execution time.

**Sorts.** Every search presents an explicit sort menu with a stated default of
best match for text queries and last updated for browses: last updated, date
published, completion date, word count (with the §15.15 runtime substitution
for media works), appreciation count, public bookmark count, public comment
count, title, author name, and random. Exact sorts are exact: a sort by word
count orders strictly by word count and is blended with no quality,
freshness, or taste signal (§15.10, §16.2). Random is a stable shuffle per
request window, so paging does not reshuffle underneath the reader. Where a
sort draws on a public aggregate, works below the display threshold of §9.5
sort at the end rather than as zero.

**Additional freeform axes.** Beyond mood (§15.8), an instance may enable
further curated classification axes — genre, AU type, POV, tense, narrative
style — as first-class, filterable, canonicalizable tag namespaces. Each axis
follows the tag workflow (§15.11), is proposed and quorum-reviewed like any
taxonomy extension, feeds autocomplete, and can be hidden by readers who do
not want it. Axes are opt-in per instance because every axis a reader must
wade past in the filter panel is a cost paid on every search.

## 15.8 Mood and tone taxonomy

Curated initial mood tags: comfort, angst-with-happy-ending, angst, cozy, adventure, slow-burn, fast-paced, episodic, dark, hopeful, humorous, bittersweet, catharsis.

Authors assign moods to their works. Readers filter by mood. Community proposals extend the taxonomy through quorum.

Moods are distinct from plot tags: they describe reading experience, not plot elements.

## 15.9 Full-text body search

Index permitted body text for published eligible local works, the requesting pseud's private imported copies, and explicitly authorized public preservation content.

Phrase search, prose and dialogue search, chapter-level matches, highlighted snippets, jump-to-match anchors, search within one work, explicit metadata-only/body-only/combined modes.

Body search does not require a globally shared body cache. Permission checks apply before counts, facets, snippets, and result serialization. Inaccessible content must not leak through counts or autocomplete.

A work this instance retains as a reference (§11.15) has no body here to index. It stays findable by metadata, and a body-only search does not match it — which is the honest answer, not a gap to paper over by indexing a summary as though it were the text.

Sanitize highlighting output. Strip executable markup before indexing. Index revision state so stale snippets can be invalidated.

## 15.10 Ranking

Only primary tags add tag-ranking boosts. Secondary tags remain filterable. Exact search is not taste-steered. Ordering on browse surfaces is governed separately by §43: `best-match` and any literal query are exempt from `for-you`, and the quality ordering shown here is what §43 calls `top`. Document scoring differences between database backends while keeping filtering and authorization consistent.

Additional signals for non-exact discovery:

- Completion rate.
- Aggregate positive-feedback ratio (reactions and public positive comments).
- Recency and update velocity.
- Author bibliography quality signals.

## 15.11 Canonicalization and metadata correction

Tag workflow:

```text
proposal → review → quorum → apply → reindex → preserve redirect/history
```

Cross-source identity proposals use an equivalent workflow.

**`M45-77` addition (2026-11-24):** a community trope group — one name expanding to 1..10 real
tags in `trope:` search — goes through this same proposal/review/quorum/apply shape. Curators
(`accounts.is_curator` OR active `curator_roles`) and accounts at or above `[tropes].proposal_min_trust`
(default 3) may propose; two independent approvals from that pool make the group active, and the
proposer may not vote. The five shipped groups stay code-defined. Spec:
`docs/spec-amendments/community-trope-proposals.md`.

Metadata correction supports title, author attribution, summary, completion status, language, source mapping, taxonomy assertions.

Authors control their authored work metadata under moderation policy. Curators cannot silently rewrite author text. Private imported metadata may be corrected locally without changing shared records. Source updates do not silently discard local overrides. Every shared correction records provenance and history.

**Rating checks:** automated heuristics flag works whose content appears inconsistent with declared rating. Flags produce suggestions, not automatic changes. The author is notified. Quorum reviews if the author disputes or ignores.

Auto-tag suggestions use deterministic rules first and optional AI later. They enter a review queue.

## 15.12 People directory

`/people` with A–Z browsing, handle/display-name search, fandom filtering, author/reader role filters where voluntarily declared, pagination, discoverability controls.

Include only pseuds that permit directory listing. Do not infer fandom interests from private reading or imports.

## 15.13 Fandom landing pages

`/fandoms/:fandom_id` with:

- Recent additions.
- Popular completed works.
- Community picks.
- Active challenges and requests.
- Recommended entry points ("where to start").
- Fandom statistics (public works, active authors).

Population is algorithmic with optional curator overrides. Entry-point recommendations may be community-nominated through quorum.

Landing pages respect all content eligibility and positivity constraints.

## 15.14 Zero-result demand insights

Optional privacy-preserving curator view of unmet search demand.

Clear collection setting and policy, exclude private-library and sensitive queries by default, avoid storing raw queries when aggregate buckets suffice, redact likely personal data, suppress low-count cohorts, bound retention, no public list of individual searches, no automatic import/publication/challenge creation.

External AI clustering requires separate explicit consent. Label clusters as observed demand, not proof that content does not exist.

## 15.15 Length histogram in search

Show a histogram of matching works by length. Filter by "under 5k", "5k–20k", "20k–100k", "100k+". Helps readers find fiction that fits available time.

## 15.16 Content notes

Four rating values are too coarse to decide with. Content notes are the fine-grained statement of what is *in* a text, as distinct from what it is *about*: tags describe subject matter, content notes describe what a reader will encounter.

The vocabulary is a controlled list, seeded with the conventional set and extensible per instance:

```text
graphic violence | on-screen character death | major character death | self-harm |
eating disorder | suicide | parental abuse | domestic abuse | sexual assault |
child endangerment | addiction | medical trauma | pregnancy loss | torture |
unreliable narrator | ambiguous ending | unhappy ending | claustrophobia |
vomit | insects | needles | drowning
```

Rules:

- **Content notes are a separate axis from tags.** A note is not a tag, is never merged into tag search, and does not appear in a tag cloud. A work is tagged `enemies to lovers`; it is noted `graphic violence`.
- **Notes are behind a reveal by default.** A reader opens them deliberately, so a note cannot spoil a story they were about to enjoy, and a reader who needs them finds them in the same place on every work.
- **Reader-configurable:** a reader marks notes they always want surfaced (shown open, without a click) and notes they never need warned about (collapsed entirely). The setting is per account and applies everywhere.
- **Author-provided by default**, with a distinguished "the author states there are no notes" state, which is not the same as "no notes were provided". The difference is real and the interface shows which one it is.
- **Community-suggested and quorum-reviewed** where the author provided none or few. A suggestion is evidence plus a note from the vocabulary; it is added by quorum (§19.4), attributed as community-provided, **shown to the author before it is shown to readers**, and removable by the author with a recorded reason.
- Content notes feed the filters (§15.7), saved views (§14.2) and the first-run flow (§7.8), and are the context the positivity filter uses when judging whether a comment is reacting to unmarked content (§12.2).
- A note is never a judgement of the work, and no surface frames one as advice against reading it.

## 15.17 Auto-created canonical entities and their review state

Signals arriving through the exchange (§11.17) name entities that the instance's
controlled vocabulary does not contain yet: a tag nobody has used, a character,
a pairing, a fandom variant. Those names are evidence, and refusing them
strands the taxonomy the instance is trying to build.

**A new name is usable immediately, and visibly so.** An entity created from a
signal may be attached to a work, appear in the tag browser, and be searched —
carrying `review_status = unverified` and a signal count. It is never presented
as curated, and any surface showing it says so.

**The unverified/curated split is what keeps growth organic.** The alternative —
holding every new name behind quorum — makes a new tag invisible until enough
people independently file it, which on a small instance is never, and it makes
the queue so large that reviewing it becomes the whole job. A name that is
unverified but usable gets eyes on it; a name that is hidden gets none.

`signal_count` is **review priority, not demand.** It orders the queue — the
name with forty distinct signals is examined before the name with one. It is
never a demand weight (§16.16), never a ranking input, and never a count of
readers: one account submitting repeatedly is indistinguishable from many
accounts submitting once, so a "how many users have this" number is not
derivable and any surface implying one is wrong.

Curating a name is §19.4 quorum work: the reviewer sets the canonical form,
merges aliases, and the entity becomes `review_status = curated`. The original
signal row is retained as provenance, never rewritten, and a work whose entity is
later split or merged records the change so a reader can see why a tag moved.

### 15.17.1 Acceptance

- A signal naming an unknown tag creates a usable, visibly-unverified entity.
- An unverified entity is never rendered as curated.
- A signal naming a known tag adds an alias rather than creating a duplicate.
- `signal_count` orders the review queue and appears in no ranking or demand
  computation.
- No endpoint exposes a count of distinct accounts holding a work.
- Curating an entity retains the originating signals.

---

# 16. Milestone 11: Discovery, Taste Influence, Recipes, and Dashboards

Include contrasting works: A protagonist/B vampire, A vampire protagonist, A supporting vampire, A/B central, A/B background, A with unknown relationship metadata, A with confirmed no romantic/sexual relationship, a private imported body containing a unique phrase, a withdrawn work containing the same phrase, works with each mood tag.

Test both databases for correct binding, negative-filter semantics, query parser round trips, phrase search, snippet sanitation, permission-safe counts, index invalidation, query complexity limits, mood filtering, fuzzy suggestion accuracy.

---

# 16. Milestone 11: Discovery, Taste Influence, Recipes, and Dashboards

Priority 4 (admin-enjoyable without monothematic) is centered here.

## 16.1.5 User-preferred engine (new)

Every user may select a single recommendation engine (or none) that overrides the instance default for all discovery surfaces.

- Configuration: the per-account setting `discovery.rec_engine` (string, registered in `domain::settings`). The instance-level counterpart is `DiscoveryConfig::rec_enabled_strategies`; the empty string means "use the instance default", which is what distinguishes "no choice made" from "chose the engine that happens to be the default".
- Default: empty → use the instance `DiscoveryConfig::rec_mode`.
- Validation: if set, must match a key in the pluggable strategy registry (if `rec_mode == "pluggable"`).
- Scope: all discovery endpoints: `/discover`, `/works/{id}`, `/api/v1/discovery`, `/api/v1/feeds`, `/api/v1/search`, `/api/v1/roadmap`, `/api/v1/admin/discovery`.
- Persistence: tied to the user’s pseud; changing pseud resets to instance default.
- Overrides: if an admin declares instance-wide forced engine, it takes precedence; otherwise, the user's choice is respected.

**API example (POST /auth/me):**

```http
PATCH /api/v1/auth/me
{
  "preferred_rec_engine": "tag_graph"
}
```

**UI:** Settings → Recommendations → "Select engine" combobox. The instance’s available engines are listed with brief descriptions.

**Behavior:** The preferred engine is cached server-side, invalidated on logout, and respected by both legacy and pluggable discovery modes. When a user’s choice matches the legacy mode’s `discovery.rec_mode`, the default behavior is unchanged.

**Error responses:** 400 if the chosen engine is not available (e.g., disabled by `rec_enabled_strategies`).

**Implementation steps (as built, M52-09):**
1. Registered `discovery.rec_engine` as a per-account `SettingKeyDef`, resolving
   against the strategy registry.
2. `rec_preference::resolve_strategies` reads the account setting, falls back to
   the instance list when it is empty, and returns the merged strategy set.
3. `rec_engine::build_registry` derives the registry from that set, so every
   discovery surface inherits the preference without re-reading the setting.

**Test coverage:** unit tests for engine resolution; E2E test: sign in as author A, set engine "author_graph”, publish work W, verify W appears in the next feed for author A under that engine.

**Dependency:** Requires the pluggable strategy registry (`rec_mode == "pluggable"`) to be implemented (M52-08). If not, the field is ignored and discovery falls back to instance default.

**Operator controls:** Via `rec_enabled_strategies` and `rec_mode`. Administrators may force a default engine via config; user preference never overrides that.

**Security:** User profile mutations use CSRF tokens. Permission enforced by `RequireSession`.

**Logging:** Include engine choice in audit logs (`discovery.preferred_engine`) with user ID.

**Metrics:** Track usage of user-preferred engines in `discovery.preferred_engine_hits` to identify power-user behavior.

**Future:** Engine selection may extend to feed composition, recommendation feeds, and the public roadmap.

---

Recent, trending by time window, content similarity, also bookmarked, similar by bookmarks, Blind Date, user-preference matching, community-suggested similarity, completion-rate weighted, mood-matched, cross-fandom dynamic matching, complete-and-under-read.

Each engine implements:

```text
generate_candidates(context, limit) → candidate IDs and baseline scores
```

All candidates pass shared eligibility rules.

## 16.1a Strategy registry and blend (ADR 0024)

The baseline engines above are the **legacy mode**. They are joined by a
strategy registry modeled on the proven FicNexus design:

```text
RecStrategy trait: generate(context, limit) → Vec<ScoredRec>
Registry: named strategies, per-strategy enable + config, resource ceilings
Blend: reciprocal-rank fusion (RRF, k=60) over enabled strategies
```

- A failing or empty strategy is skipped, never fatal; the fallback chain
  ends in popularity.
- `rec.mode = legacy | pluggable` (config, default `legacy`). Switching is
  preceded by shadow-mode evaluation on the same candidate sets.
- **Golden legacy-parity test**: in `legacy` mode the registry path must
  reproduce the current `discovery::blend` output exactly on a frozen
  fixture set. The neutral behavior is frozen before any strategy is added.
- Strategies land incrementally: co-occurrence (bookmarks/reads),
  time-decayed activity, tag graph, author graph, sequential, completion
  weighted, curator prior, bandit exploration, external sidecar. Embedding
  and matrix-factorization strategies are feature-gated on an AI provider
  being configured (they degrade to disabled, never to an error).
- Recipes (§16.3) compose over strategies: a recipe names strategies and
  weights; the blend honors them within the operator's resource ceilings.
- Taste gravity (§16.16), the diversity budget (§16.17), and the ordering
  contract (§43) apply **after** the blend, identically in both modes —
  influence layers never move inside a strategy.

Private bookmark and rating data are not silently pooled. Use explicitly permitted signals, aggregation thresholds, documented retention.

**Feed reason transparency.** Every feed response may include, per item, the recipe reason — which of the reader's own recipe terms matched ("because: fandom:HP, tag:time travel"). This is the `reason` field of the engine contract (§16.1); surfacing it to its owner is the default. It is explicitly distinct from the administrator-influence secrecy rule (§0.3): truth about one's own feed costs nothing, and §16.5's dial governs the part that is not the reader's own. A reason may name an *instance-level* term only for a topic declared `public = true` (§0.4); otherwise it degrades to one undifferentiated line (§16.16.2).

## 16.1b Per-user engine preference

A reader may choose which recommendation strategy produces their recommendations,
and the choice is remembered and honored everywhere a recommendation is
produced.

- **One preference per pseud, not per account.** A reader who wears two faces
  may want different recommendations from each, and a preference attached to
  the account would silently apply to both. This is the same per-pseud rule as
  the search and content settings of §46.3.
- **Stored as a setting, not a column** (`discovery.rec_engine`), in the same
  per-pseud setting store as §46.3's other namespaces. The setting is one of
  several per-pseud preferences, and a column would have to be re-migrated for
  each.
- **Unset means "instance default"**, never a null engine and never a silent
  choice on the reader's behalf. An empty value is the instance default.
- **Validated against the enabled strategy set at write time.** An engine the
  operator has not enabled is refused with the accepted values named, on the
  same reasoning as §0.4.7's instance mode: a setting that silently falls back
  is worse than a setting that refuses. The refusal is `422` — the code this
  codebase already uses for a well-formed request whose value is not one the
  instance accepts — not a bespoke status.

**The operator's enabled set wins, and the reader is told.** A preference
recorded before an operator disabled that strategy is *remembered but not
honored*, and the surface says so rather than quietly substituting another
engine. A reader who chose `tag_graph` and finds it gone learns that the
instance changed, rather than believing their choice is being applied. The
stored value is not cleared on disable — re-enabling restores the choice, which
is what "remembered" means.

Every surface that produces a recommendation reads the preference through one
resolver: discovery, feeds, search-as-you-type, the arena, and the author's own
"more like this". A surface that produces its own recommendations without the
resolver is a defect, not a variation.

## 16.2 Administrator taste profile

Explicitly selected taste-source profile. Exclude moderation sessions, troubleshooting, import tests, accidental opens, activity marked private-from-learning.

Signals: explicit likes/dislikes, selected bookmarks, private ratings, optional completion events, admin seed prompts, wishlist items.

One profile, recomputed on demand and inspectable by its administrator. Long-term and recent behavior are both inputs; the blend is an implementation detail, not a published number, and it is not tuned before there is evidence to tune against. Profile versions are kept so an administrator can see what changed and when.

## 16.3 Influence layer

Administrator affinity is one bounded multiplier inside the reader's own recipe, not a term in a published scoring formula. The reader may set its weight to zero (§16.5); that zero is the strongest influence control in the system, and it is a dial rather than a switch.

Additions: relevance floor, author concentration limits, repetition limits, negative-feedback cooldowns, diversity reranking, completion preference, positivity ratio consideration. The weights among these are tunable, not universal guarantees, and are not printed in the interface because a score this specific invites exactly the inference §0.3 forbids.

## 16.4 Diversity budget

Explicitly reserve configurable percentages of recommendation slots for:

- Outside-admin-taste content.
- New authors (below a threshold of works or readers).
- Underrepresented fandoms.
- Different moods than the reader's usual preferences.

Diversity budgets prevent taste-profile collapse into a feedback loop. Configurable per user and by admin. Default budgets are non-zero.

## 16.5 Meaningful opt-out

Setting:

> Include this instance's evolving discovery preferences alongside your own interests.

The control is a **dial, not a switch**: a weight from zero to the maximum the instance allows. Zero removes administrator influence from candidate generation, ranking, reranking, recipes, dashboard widgets, prompts, challenges, notifications, and cached recommendations. Those surfaces are enumerated in §43.1, and the dial covers every one of them; there is no separate per-surface strength control (§43.4). Any weight above zero is stated to the reader in plain words ("a little", "some", "as the operator suggests") without exposing numbers that invite inference.

Individual recommendations need not carry administrator-specific labels, but explanations must not be fabricated.

Private taste profiles are not returned to users, recipes, or plugins. External engines receive baseline context; the host applies any permitted private influence afterward.

Public behavior may permit broad inference; do not promise mathematical secrecy.

## 16.6 Community similarity suggestions

Readers may suggest "If you liked this, you may like that."

Optional rationale, spoiler marking, up/down usefulness votes, reporting, withdrawal, duplicate consolidation, eligibility and block enforcement.

Separate from machine-generated similarity. Votes count unique accounts internally, do not reveal hidden pseud linkage, affect this recommendation signal only, grant no trust or moderation authority.

## 16.7 Recommendation recipe builder

A recipe is declarative configuration, not arbitrary code.

Combines baseline engines, weights, filters, diversity settings, exclusions, completion preference, bounded boosts, reranking options.

Support preview, save privately, publish, install, duplicate, remix/fork, version history, reset.

Recipes cannot override eligibility, re-enable opted-out administrator influence, access hidden taste vectors, search someone else's library, buy ranking, or grant execution permissions.

Public recipes remove private object references. Installation validates schema and resource cost. Marketplace-listed recipes integrate with paid extensions without requiring WASM execution.

- **Per-surface recipes.** One recipe may serve `/discover`, another the library "updates" feed, another the e-mail digest. A single global recipe would make the feature far less useful; surfaces are selected per recipe.
- **Recipe inheritance ("start from").** New readers do not build from a blank page: three first-party recipes — Fresh, Blind Date, Completionist — ship as ordinary saved recipes, inspectable and forkable. They cost nothing (rows in the same table) and they teach the feature.
- **Recipe diff view.** Installing a recipe shows what it would change relative to the reader's current one. Without this, recipes are a black box people install blind.
- **Ephemeral "for now" overrides.** A reader can say "only completed works this session" without editing a saved recipe — the one-tap temporary filter of §15.5, pinned above the feed.

**Scripting is not part of recipes.** Users who want trigger-based automation build extensions in the WASM sandbox (Milestone 21). This is a deliberate security choice: declarative configuration cannot exfiltrate data or execute arbitrary code.

## 16.8 Widget-composed dashboard

First-party widget registry and default layout factory.

Initial widgets: continue reading, recent library updates, import progress, saved views, drafts, followed authors, selected recommendation engine, community subscriptions, optional writing opportunity, watched authors, cheer received (for authors), positive feedback received (for authors), reading goal progress.

Add/remove, reorder, resize within accessible constraints, per-pseud layouts, mobile adaptation, reset, safe mode.

The default layout is named, not implied: **Continue reading, Library updates, Saved views, Discover**. First run offers a choice between a reader home and a writer home — different default widgets from the same registry, no second code path. Widget configuration lives in the widget: each widget carries its own small settings control for its parameters, so configuration is not reachable only through the recipe builder.

Dashboard is not the only route to essential features. Third-party widgets use extension permissions and bounded data APIs.

Multiple dashboard views per pseud allow different layouts for different purposes (reading, writing, moderating).

## 16.9 Automatic and admin-seeded writing opportunities

Generate optional trope combinations, weekend prompts, response-fic opportunities, challenges, "write next" suggestions.

**Wishlist board:** any user (including admin) posts "I'd love to read a fic where X." Others can claim, write, and link fulfillments. Admin wishes appear as one stream among many, not preferentially featured.

Wishlist voting: users upvote wishlist items to surface demand. Votes are demand signals, not obligations for authors.

**Request candidates:** for each open wishlist item, the system identifies which of the viewing user's own bookmarked or authored works might match. Only the user's own content is scanned. Match suggestions never scan other users' private libraries.

Use deterministic pools first. AI is optional. Combine writer interests with instance affinity only when enabled. Never invent human sponsors, commissions, or community demand.

## 16.10 Blind-spot and surprise-me modes

- **Blind-spot suggestions:** "You've never read Fandom B, but it has 40 works matching your preferred dynamics."
- **Surprise-me mode:** reader explicitly requests recommendations outside their profile. The system inverts usual weighting.
- **Temporary taste boosts:** admin can temporarily boost a trope, fandom, or dynamic for a month without altering the long-term profile.

## 16.11 Editorial curator picks

Trusted curators and the administrator may feature works with short rationales. Displayed in a dedicated `/discover` slot separate from algorithmic recommendations.

Curator picks:

- Are attributed to the picking pseud.
- Include a short rationale.
- Rotate periodically.
- Do not affect ranking beyond the featured slot.
- Are subject to quorum review if disputed.

## 16.12 Administration

```text
/admin/discovery
```

Controls: taste sources and their membership (§16.15), signal inclusion, learning pause, influence pause, recency, weights, the §16.16 weighting mode and its floor/ceiling bounds, the demand diversity budget, profile history, reset and rollback, aggregate evaluation, recommendation cache invalidation, diversity budget tuning, temporary boosts, editorial pick slots, the browse-sort defaults of §43.4, and the §43.6 per-surface exposure report.

## 16.13 New voices and the cold start

A first work has no readers, and a reader choosing between two unknown works picks the one with history. Without a deliberate counterweight, an archive's newest authors are its least visible, which is the opposite of what keeps them writing.

- **New voices slot:** a discovery surface reserved for recent works by authors below a configured threshold of published works or followers, sized and placed so it is a real slot rather than a token one, and presented as one stream among the discovery surfaces rather than as a banner.
- **First-work marker:** a reader-facing indication that an author is new, framed as an invitation to encourage rather than as a caveat about quality. The author may hide it.
- **Early reader recognition:** a reader who reads, rates or reacts to a work within a configured window of its publication, while it has few readers, receives a badge or credits for it. The threshold and window are configuration, the reward is never a ranking and carries no governance weight, and it cannot be farmed by publishing and reading one's own work — the anti-farming rules of §28.11 apply unchanged.
- **Short blind-date residency:** a newly published work that has not yet been shown to anyone enters the blind-date pool (§16.10) for a bounded period, so a first work is guaranteed some exposure without being guaranteed attention.
- **The slot's effect is measured and reported** to the administrator like any other discovery surface, including whether works it surfaced are continued by their authors.

Nothing here overrides a reader's stated preferences, and no reader's discovery is flooded by new works: the slot is bounded, labeled and excludable.

### 16.15 Taste sources

§16.2 defines *a* profile: the administrator's. An instance may instead — or also — steer by one
or more **taste sources**, so "what this instance is about" can be drawn from the operator, a
configured subset of users, or a role, without becoming a second mechanism.

```toml
[discovery.taste_sources]
sources = [
  { kind = "admin" },
  { kind = "cohort", members = ["pseud-a", "pseud-b", "pseud-c", "pseud-d", "pseud-e"] },
  { kind = "roles", roles = ["tl4+"], min_members = 5 },
  { kind = "long_term_users", min_members = 5, min_tenure_days = 90, min_contributions = 5 },
]
```

- **`long_term_users`** — a virtual source derived from accounts meeting all three gates: account age ≥ `min_tenure_days` (default 90), contribution count ≥ `min_contributions` (default 5, using §16.16.1 contribution events — imports, fulfilled bounties, accepted curation, not logins), and the source as a whole must satisfy the same ≥ 5 cohort floor. This prevents an operator's handful of alt accounts from steering discovery. The composite signal is the aggregate reading-writing taste vector of qualifying accounts, recomputed on the same cadence as the admin profile.
- **Cohort floor.** A cohort or role source needs at least `min_members` (default 5) distinct
  accounts, validated at startup (§38.1). Below that the source is refused with a named reason: a
  small cohort *is* a person, and the operator's taste would be inferable from its public reading,
  which §0.3 forbids.
- **Opt-in and withdrawal.** A cohort member consents before contributing and may withdraw, at
  which point the source recomputes from what remains. A member never learns *how much* their
  behaviour moved a result — the §39.4 silence contract.
- **The §16.2 exclusions are absolute.** Moderation sessions, troubleshooting, import tests and
  accidental opens are never signals, from any source.
- **One dial.** §16.5's weight governs the *combined* influence. There is no per-source dial: a
  per-source control would reveal the source structure the cohort floor exists to hide.
- **Versioning and rollback.** Each source keeps §16.2's profile version history, so an operator
  can see what changed, when, and revert it.
- **Reason fields.** §16.1's `reason` may name an instance term only for a topic declared
  `public = true` (§0.4). Otherwise it degrades to one undifferentiated line, which is the single
  shape §16.3 permits for instance influence.

**Acceptance.** A cohort of four accounts is refused at startup and a cohort of five is accepted.
No member can distinguish "my contribution mattered" from "it did not". Withdrawing a member
recomputes the profile and changes no other reader's dial value. A private-topic instance never
emits a theme term in a reason field.

### 16.16 Demand weight — a reader's pull on unwritten content

A reader's **demand** signals — a wishlist vote (§18.5), a bounty's visibility and queue position
(§20.5), a prompt vote (§18.5), which "write next" opportunity surfaces first (§16.9) — carry a
weight. That weight decides what this instance asks for next. It never affects a published work's
search or discovery rank (§15.10), never affects trust or governance (§19.1, §34.3), and is never
purchased (§0.3).

```text
demand_weight = trust_multiplier(trust_level)           // safety ramp, §19.1 ladder
              × taste_multiplier(theme_affinity)        // silent; floor … ceiling
              × contribution_multiplier(domain_record)  // earned; windowed, decaying
```

**Every bound is configuration, not a constant:**

```toml
[weighting]
mode = "trust_taste_contribution"  # flat | trust | trust_taste | trust_taste_contribution
taste_floor = 0.75                 # the taste multiplier's floor — operator-configurable
taste_ceiling = 1.25               # its ceiling — operator-configurable
contribution_floor = 1.0           # the contribution multiplier's floor
contribution_ceiling = 2.0         # its ceiling
contribution_window_days = 180     # how far back contribution is counted
demand_diversity_percent = 20      # must be > 0 (§16.4's precedent)
```

`mode = "flat"` is the off switch and is always available: every demand signal weighs 1, exactly
as `[directory].vote_weighting = "flat"` already does for §39.4. Widening the range is the
operator's call; what no configuration can do is reverse a plain majority (§16.16.3).

**There is no XP, level, points or reputation value here, and this section deliberately
introduces no new unit.** The weight is computed when it is used, from signals the instance
already keeps, and is never accumulated into a number a user owns, earns, or can point at. Where
recognition is meant to be *visible*, it is episodic — §9.7.5's weekly and monthly leaderboards
and §9.7.6's badges — and the reader-facing reward for the same behaviours is a badge, a
placement, or credits.

#### 16.16.1 What the contribution term may count

This list is the specification. A metric outside it is a defect to fix, not a weight to tune.

| May count | Never counts |
|---|---|
| Finishing works with strong §9.7.4 quality signals, **in the domain the demand item belongs to** | Chapters read, works published, words written, posts made, hours online, days logged in |
| Bringing the instance works it did not have: a new-to-instance import, a first translation, a first narration edition (§11, §22, §24) | Re-importing a work the instance already had |
| Fulfilling demand: a wishlist item or a bounty, requester-confirmed (§9.7.2) | Fulfilling one's own request, or a request from an account with the same owner |
| Curatorial labour that survived review: accepted canonicalisation (§15.11), approved quorum decisions (§19.4), §33.3's tag-wrangling queue | Votes or reports filed without review; sanctions issued; proposals rejected |
| Positive feedback *delivered*: a comment that passed §12 and reached its author; a constructive review where the author opted in | Reactions alone, ratings alone, private bookmarks |
| Recency-weighted quality: §41.1's half-life on the works involved | Account age, credit balance, subscription tier, bounty size, follower count |
| **Latent demand:** a signal through the exchange (§11.17) for a work the instance does not hold | A count of submitters, as though it were a count of readers |

Latent demand is the one form of demand that arrives from outside the instance's
own user base, and it is genuinely additive: a reader on a sister instance who
cannot find a work has told us something no local account could. It enters as a
**distinct-work signal**, not as a vote — the demand item is created or
reinforced once per work per submitting instance, and re-signalling the same work
adds no weight. The count of submitters is never a count of readers (§15.17), so
it cannot be read as a headcount and is never shown as one.

Two clarifications, because both are easy to get wrong:

- **The term is domain-scoped and windowed.** Contribution to fandom A does not lift a reader's
  weight on a demand item in fandom B, and it decays on a documented half-life over
  `contribution_window_days`, so a weight reflects recent work rather than a historical high-water
  mark. Otherwise an instance's early contributors would hold the demand queue permanently.
- **Quality is uncontested quality.** A work §33.2 marks `contested` contributes nothing until a
  quorum clears it, and the §9.7.8 anti-gaming rules (time-on-page, unique accounts, pseud
  isolation, self-action exclusion) apply unchanged.

#### 16.16.2 What is visible

| Instance declares | Mechanism documented? | A reader may see their own weight? | Reason fields may cite theme terms? |
|---|---|---|---|
| ≥1 topic `public = true` | yes — plain words, no numbers | yes, in coarse buckets ("a little", "some", "as the operator suggests") | yes, for public topics only |
| only `public = false` topics | mechanism documented, **components never** | **no, never** | no — one undifferentiated line |
| no topics declared (the default) | mechanism documented, **components never** | **no, never** | no — one undifferentiated line |

The mechanism is always documented; the *components* are what silence protects. §0.4.3's default —
"Kink-focused instances are the default; declaring anything is the deliberate act" — therefore puts
the default in the silent column, which is the safe direction. No weight appears in any API
response, export, error message or log line, and a test asserts the absence rather than trusting
the review (§41.3's pattern).

#### 16.16.3 The guards

Three properties hold under every configuration, and the first two close gaps that exist in §39.4
today:

1. **The floor is relative to the ceiling.** `taste_floor × taste_ceiling ≤ 1.0` must hold, so a
   single aligned vote can never outweigh two unaligned votes of equal trust. Startup refuses a
   configuration that breaks it, and the effective floor and ceiling are published on
   `/api/v1/meta` beside the instance's other operator-policy disclosures (§0.4.3, §20.10.7).
2. **Majority integrity.** A weighted bloc may **reorder** demand; it may never **reverse** a
   plain majority. Concretely: while `mode ≠ flat`, a demand outcome follows the weighted score
   only while the unweighted (one-account-one-vote) outcome agrees; if the two disagree on the
   outcome — which item surfaces first, which bounty is promoted, which proposal passes — the
   decision routes to §19.4 quorum review instead of resolving on weights. This is the property
   that keeps a taste-weighted queue from becoming a taste-filtered one.
3. **A demand diversity budget.** `demand_diversity_percent` (default 20, must be `> 0`) of the
   demand the instance surfaces must carry **no** boost from any term — the §16.4 diversity budget
   applied to supply rather than to display. §16.4 already establishes the shape: configurable,
   default non-zero, and the mechanism that keeps an instance from becoming monothematic.

#### 16.16.4 What demand weight never does

1. **It never ranks published works.** A work's search or discovery position is decided by §15.10,
   never by its author's or its voters' weight; otherwise an aligned reader becomes a marketing
   channel and §0.3's ban on purchased ranking acquires an alignment-shaped loophole.
2. **It never converts money into influence.** Bounty size buys fulfillment priority — that is what
   escrow is for — and contributes **zero** to the weight. §33.2's rule for rating weights ("from
   trust alone, never from credits, subscriptions, bounties or marketplace revenue") applies here
   unchanged, and now explicitly includes any future gamification unit.
3. **It never touches trust, moderation, quorum or sanctions** (§19.1, §19.2, §34.3). It is a
   demand signal; it is not a safety signal.
4. **It never obligates an author.** §18.5 stands: votes surface demand and do not obligate
   anyone; §16.9's rule against inventing human sponsors, commissions or community demand stands
   too.

#### 16.16.5 Tables

| Table | Important fields |
|---|---|
| `taste_sources` | id, kind (admin/cohort/roles), config_json, min_members, created_at, disabled_at |
| `taste_source_members` | source_id, account_id, consent_at, withdrawn_at |
| `demand_weights` | account_id, domain_key (fandom/tag scope), weight_bp, trust_component_bp, taste_component_bp, contribution_component_bp, computed_at, expires_at |
| `demand_weight_history` | id, account_id, domain_key, weight_bp, reason, computed_at |
| `demand_signal_events` | id, account_id, domain_key, signal_kind, reference_id, weight_bp, created_at, expires_at |
| `demand_diversity_state` | period, surfaced_with_boost, surfaced_without_boost, budget_percent |

`demand_weights` is ciphertext-of-intent — a computed number kept for audit and recomputation —
and no endpoint serialises it (§16.16.2).

**Acceptance.**

- With `mode = "flat"`, every demand signal weighs 1 and the ordering is identical to the
  unweighted one.
- A TL4 vote and a TL0 vote on the same wishlist item move its demand score by different amounts
  under `trust_taste_contribution`, and by the same amount under `flat`.
- Two readers with identical contribution records but disjoint domains have different weights on a
  demand item in fandom A, and identical weights on an item in neither.
- A configuration with `taste_floor × taste_ceiling > 1.0` is refused at startup with a named
  reason; the effective bounds are readable on `/api/v1/meta`.
- Twenty aligned high-weight accounts and two hundred unaligned voters reach opposite outcomes only
  by routing to §19.4 quorum review; the weighted result never silently overturns the unweighted
  one.
- A funded bounty raises its own fulfillment priority and changes the funder's weight by zero.
- At least `demand_diversity_percent` of surfaced demand carries no boost; setting the value to
  zero is refused.
- No endpoint, export, error message or log line contains a weight, a component, or a reason
  naming a private topic; the absence is asserted by test.
- Removing a cohort member recomputes the affected profiles, and no remaining reader's dial value
  changes.

#### 16.16.6 What this section deliberately does not do

- **No new unit.** No XP, levels, points, reputation or "standing" — the weight is a computation, not an asset (§9.7.1's episodic rule, §28.10). §35.2's forum karma is neither extended nor reused for this.
- **No reader-facing progress toward influence.** A progress bar toward power over what others
  write is a streak-shaped dark pattern (§0.2). Recognition is where progress lives: a badge, a
  leaderboard period, a credit balance.
- **No obligation, no commission, no promise.** A high weight makes a request louder, never more
  likely to be fulfilled than an author decides.
- **No second dial.** §16.5's single weight governs instance influence everywhere; this section
  adds none.

## 16.14 Freshness

Recency is already an input to ranking; freshness is the reader-facing statement of it.

- **"Updated this week" and "Newly completed" filters** in search and saved views, derived from the publication event log (§4.3) rather than from a timestamp on the work row.
- **Active author indicator** on a work card, derived from the same activity status as §8.8 and never from a private signal.
- **Newly completed is a discovery slot of its own:** a reader looking for something to finish in one sitting is not served a filtered view of trending.
- **Decay in trending:** a work's contribution to a trending calculation decays with age since its last publication event, so no work holds a trending position indefinitely on the strength of one event. The curve is configuration, is stated on the administrator's discovery page, and **is never applied to a reader's own library, bookmarks or follows.**
- Freshness never buries the archive: a reader who narrows by fandom and mood still sees the best matches regardless of age, and a decayed trend score never removes a work from a filtered result.

## Acceptance

- Opt-out changes candidates and scores across all surfaces.
- Exact and chronological sorts remain exact.
- Missing profiles fall back to baseline.
- Blocked or ineligible content never enters displayed results.
- Minors receive policy-appropriate discovery.
- Recipes cannot bypass host policies.
- Recipes cannot execute arbitrary code.
- Dashboard reset works even with a broken widget.
- Taste alignment never affects governance or trust.
- Taste alignment never adds to a recognition a user can see; the leaderboards and badges of §9.7.5–§9.7.6 are earned from quality signals alone (§16.16.1).
- A reason names an instance term only when the topic is public (§16.15, §16.16.2).
- A demand outcome is never reversed by weights against a plain unweighted majority (§16.16.3).
- Diversity budgets are honored under load.
- Request candidates only scan the requesting user's own content.

---

# 17. Milestone 12: Comments, Forums, Groups, Messaging, and Presence


---

## 17. Milestone 12: Comments, Forums, Groups, Messaging, and Presence

> **2026-09-20 revision.** Work-page discussion has been re-specified in
> §35.0: the default mode for new works is `ThreadOnly` — typed-vote
> reaction bar on the work page, all text discussion in the linked forum
> thread. `CommentsOnly` (this section's comment surface) remains a
> supported per-work mode indefinitely, and `Both` exists behind an
> admin warning. §17.1 below is therefore the `CommentsOnly`/`Both`
> behavior, not the default. Forum votes are typed votes under §35.2.

## 17.1 Comments and reviews

Work/chapter comments, replies, appreciation, spoiler formatting, appropriate edit history, author locking, reporting, block/mute enforcement, review moderation under the positivity framework.

All work/chapter comments and reviews pass through the positivity filter (Milestone 12).

Limit nesting depth and flatten deeper replies clearly.

## 17.2 Forums

Categories, boards, topics, posts, polls, reactions, pins, locks, subscriptions, pagination, topic tags, forum full-text search, mentions, read state and unread badges, post drafts, scheduled posts.

Forum posts have a lighter positivity policy: constructive disagreement is allowed; hostility and personal attacks are filtered.

## 17.3 Read state

Per-pseud topic high-water mark using stable post ordering. Opening a topic marks only content actually presented under the documented read policy. Paginated entry does not mark unseen later pages read. Writes bounded, monotonic, idempotent. "Mark topic/category read" is explicit. Deleted or hidden posts do not break cursors. Counts exclude inaccessible categories.

## 17.4 Forum search and tags

Search includes topic titles, post bodies, category scope, author, topic tags, dates, safe highlighted snippets.

Permissions apply before counts and snippets. Topic tags are distinct from fiction taxonomy but may share canonicalization infrastructure. Support scoped tag aliases, merge history, tag pages.

## 17.5 Mentions and notification preferences

`@handle` mentions with disambiguation. Mention creation checks visibility, blocks, unsolicited-contact restrictions, rate limits, minor-protective policy.

Per-category/topic watch levels: `muted | normal | tracking | watching`.

Notification settings: in-app, email, push, immediate versus digest, quiet periods, followed topics, mentions and replies — configurable per event type through the notification routing table (§46.4).

Email digests optional and unsubscribeable without login where safely possible.

## 17.6 Groups

Roles: `owner | manager | member`. Visibility: `public | approval_required | private`.

## 17.7 Messaging

Conversation invitations, direct messages, group conversations, chat rooms, leave/mute/block/report, unsolicited-message restrictions, minor-protective defaults.

Persisted messages authoritative; live delivery is optimization. Do not claim end-to-end encryption.

## 17.8 Real-time delivery and catch-up

Common event envelope with durable cursors. WebSocket delivery, SSE read-only delivery where suitable, polling fallback, catch-up through opaque `after` cursor, duplicate suppression, reauthorization on reconnect and catch-up, gap recovery when cursor expires.

Single-process operation uses in-process fan-out plus durable storage. Optional Redis pub/sub distributes across processes; it is not the event history.

## 17.9 Presence and typing indicators

Presence and typing indicators are strictly opt-in per pseud.

Rules:

- Default off for all pseuds.
- Cannot leak across pseuds on the same account.
- Not visible to blocked or muted users.
- Not shown in public listings; only within conversations the user is a member of.
- Presence granularity: "active now" only, no last-seen timestamps.
- Typing indicators appear only when the user is actively typing in a specific conversation, cleared after a short timeout.

Presence infrastructure uses ephemeral in-memory state; no long-term presence history is stored.

## 17.10 Scoped sanctions

Category- or group-scoped posting timeout, reply restriction, topic-creation restriction, access ban where policy permits.

Every sanction records scope, reason, start, expiry, issuer, review reference, appeal path.

Forum reputation points and posting-volume leaderboards are not implemented.

## 17.11 Reading clubs

Groups can form reading clubs: pick a work, read on a schedule, discuss chapter by chapter in a linked forum thread. Reading club discussions bypass the individual author feedback filter but remain subject to forum policy.

## 17.12 Fandom-specific spaces

A large fandom has its own norms, in-jokes and moderation needs, and one general forum serves none of them well.

A fandom space is a group (§17.6) bound to a fandom, with:

- Its own sub-forums, topic tags and read state, built on the existing community machinery rather than a second forum implementation.
- **Its own moderators, appointed through the same quorum process as any other moderation appointment** (§19.4), with the same accountability, appeal path (§19.10) and modlog (§19.12). A fandom appointment is scoped to that space and confers nothing instance-wide, and it is gated on trust level rather than on any role.
- Its own content-note conventions, which may **add** notes to the instance vocabulary for works carrying that fandom (§15.16) and may never remove the instance's own.
- Its own events, challenges and reading clubs (§18.2, §17.11), linked from the fandom landing page (§15.13) alongside the works.
- Its own welcome text, written by its moderators, subject to the instance's positivity rules.

A fandom space is public by default and its moderators may set it to approval-required or private. A fandom with no space has no space: none is created automatically, and the landing page states whether one exists.

## Acceptance

- Removed members lose access.
- Private topics cannot be fetched by ID.
- Read badges accurate under pagination.
- Mentions do not bypass blocks.
- Digests omit newly inaccessible content.
- Reconnection does not duplicate messages.
- Redis failure does not lose persisted posts.
- Expired sanctions cease to apply.
- Reporting exposes only appropriately scoped evidence.
- Reading club discussions do not leak private content.
- Presence and typing indicators respect opt-in setting and pseud isolation.

---

# 18. Milestone 13: Collections, Challenges, Requests, Wishlists, and Writing Events

## 18.1 Collections

```text
submitted → approved/rejected
approved → withdrawn/removed
```

Curator roles, invitations, submission approval, sections and ordering, work-owner withdrawal, preservation-batch provenance links.

Collections do not grant permission to republish or expose private imports.

## 18.2 Challenges

Signups, prompt pools, assignments, claims, deadlines, reveal dates, anonymous-until-reveal submissions, fulfillment, withdrawal.

Represent variants through a shared configurable workflow. Named variants
include exchanges with assignments, pinch hits (reassignments when a
participant defaults), treats (bonus fulfillments for unassigned prompts),
fests with open prompt pools, and Big Bang variants with draft checkpoints and
artist pairing. A variant is a configuration of the same signup, assignment,
claim, deadline and reveal machinery, not a hard-coded event type.

**Finished-work reading challenges:** "Read 5 completed fics under 10k words this month." Encourages completed-work reading.

Reading challenge completion is private by default and grants a recurring badge plus its credit bonus (9.7.6). It produces no public ranking and no trust reward.

## 18.3 Mentorship and beta-reading

Applications, availability, interest matching, invitations, session/task completion, reporting, private participation settings.

**Reciprocal beta-reading matching:** authors opt in with fandoms, strengths, and needs. System matches pairs for mutual beta reading.

## 18.4 Sprints

Start/end time, optional shared room, private/public counters, manual word-count updates, no publication requirement, no compulsory streaks.

## 18.5 Requests, bounties, and wishlists

Implement request handling now. Attach credit escrow after the ledger milestone.

Distinguish:

- Search help.
- Recommendation request.
- Writing prompt.
- Wishlist item (no obligation).
- Commission or bounty (with escrow).
- Preservation request.

Wishlists are public boards where anyone can post "I'd love a fic where X." Others can claim. Fulfillments link back to the wishlist item.

Admin wishlist items are marked as such but do not receive preferential featuring.

Wishlist voting surfaces demand, weighted by §16.16's demand weight. Vote counts are visible to all users and to potential fulfillers as an aggregate; a per-user weight is never shown to anyone (§16.16.2). Votes do not obligate authors.

## 18.6 Editorial curator picks

Trusted curators (and the administrator) may feature works with short rationales in the dedicated discovery slot (Milestone 16).

## 18.7 "Best of" community-voted lists

Periodic community votes for completed works by category (fandom, mood, length, etc.). Separate from algorithmic trending. Voting requires trust level and completes with quorum review.

## 18.8 Collaborative drafting tools

Contributors are already modelled (§4.3, §8.7). These are the tools that make working on one work together possible without leaving the platform.

- **Shared outline:** a per-work planning document, editable by contributors with write access and private to them.
- **Beta-reader inline comments:** anchored to a passage in a chapter revision, visible only to contributors and invited beta readers, and entirely separate from public comments and from the positivity filter (§12.1). This is a private author-to-beta channel where blunt criticism is the point, and it is never delivered to the author as reader feedback. Resolvable, and never published with the work.
- **Revision comparison:** a side-by-side or unified diff between any two revisions visible to the contributor, so a co-author can see what changed and who changed it. The revision history is already append-only (§8.5); this adds the reader for it.
- **Round-robin assignment:** for a multi-author work, an optional ordering of who drafts which chapter, shown on the contributor view and not published.
- **Contribution notes:** each revision may carry a note naming its contributor's contribution, used to compile public attribution on request rather than asserted automatically.

Beta-reader inline comments are the one place in this specification where text is deliberately not positivity-classified, and it is stated here so the exemption is a decision on the record rather than an oversight: the classification exists to protect authors from readers, and a beta reader is not a reader.

## 18.9 Reading paths

A reading path is an ordered, curated walk through several works, and it is a first-class content type: ownable, editable, bookmarkable, shareable, commentable and rateable.

- Each stop names a work, an optional curator's note on why it is there, and whether it is required or optional.
- A path states whether order matters; a path where it does not is displayed as a list rather than a sequence.
- Progress through a path is tracked per reader and private by default, using the same completion machinery as a work (§9.8).
- Paths may be public, unlisted or restricted, are searched with the standard filters, and appear in collections, series listings and the fandom landing page (§15.13).
- Community paths may be created by any reader; featuring one is a curator decision (§18.6) and never a popularity vote, and a path's rating rates the curation rather than the works inside it.
- A path lists every stop's availability, so a reader who may not read one work still sees the shape of the whole and decides for themselves whether to skip it.
- A path never reorders or re-ranks the works it contains, and a work's position in a path changes nothing about the work.

## 18.10 Gift works and dedications

A work may be gifted to a reader or dedicated to one or more pseuds.

- The author names the recipient pseud at or after publication. The gift shows
  on the work page, in the recipient's gifts listing, and nowhere else.
- The recipient is notified once. A recipient who does not want gifts can
  decline them account-wide, which stops new gifts and hides existing ones
  from their listing without touching the work.
- A gift confers nothing between the pseuds — no follow, no contact
  permission, no exception to blocks. Gifting a user who blocks the author
  fails with a validation error that does not reveal the block.
- Gifts and dedications are public attribution, the same surface class as the
  contributors line: the recipient's display name appears, never anything
  about their account.
- A challenge fulfillment with a named recipient (§18.2) and a gift are the
  same link seen from two sides, not two records.

| Table | Important fields |
|---|---|
| `work_gifts` | work_id, recipient_pseud_id, gift_note, challenge_fulfillment_id, created_at, declined_at |

## 18.11 Gift exchanges and big bangs: the pairing

An exchange is an `events` row (§18: name, document, creator) whose participants declare terms and
are then **paired**: one giver per recipient, nobody for themselves, and the pairing secret until
the organiser reveals it. §18.5 already serves the anonymous prompt/fill board (`requests` +
`claims` + `anonym_until`); this section is only the pairing, because a second prompt board would
be a second opinion about the same act.

**Participants are pseuds.** `events.created_by` and `event_participation.account` are both written
with the caller's **pseud id** by the §18 routes, despite the column's name; the matcher pairs what
is in them, and `exchanges` names its kinds accordingly (`excludes_pseud`).

**The names are kept, and the cost is recorded.** A rename would rewrite an applied migration and
every matcher that reads these columns, to make a name truer for readers of the DDL and nothing else.
The cost of keeping them is that **neither identity gate sees these columns**: §11.16's snapshot gate
matches `account_id` and not a bare `account`, and the erasure scan matches `account_id`,
`*_account` and `*_account_id` and not a bare `account` or `created_by`. Both are silent about these
two, and the same is true of 66 other columns (M45-63). Deciding a column's treatment by hand here,
in prose, is what the gates exist to stop relying on — so the gap is a requirement, not a footnote.

- **Terms are whole, not appended.** `PUT` replaces the set. A preference is not a log: "remove a
  fandom" is the same verb with a shorter list.
- **Values are normalised once, on the way in** (trimmed, lowercased, inner whitespace collapsed,
  deduplicated), because the matcher compares strings and `Dragon  Age` is `dragon age`.
- **A self-exclusion is refused, not dropped.** Dropping it hides a misunderstanding of the field.
- **Terms from somebody who never joined are refused**, naming the field: a stored row the matcher
  never reads is a person who believes they are in an exchange they are not in.
- **Maximum cardinality first, weight second.** The matcher computes a maximum matching over the
  allowed edges (no self, no exclusion in either direction), so "most people paired" is never
  reported as success, then improves total weight by deterministic 2-opt swaps. Weight is integer
  (`3 × shared fandoms` in both directions, `+1` for any overlap) and ties resolve by account id, so
  two runs over shuffled input produce the same pairing.
- **An impossible pairing is a refusal naming the accounts, and it writes nothing** — not even the
  pairs it could have made. Half an exchange promises gifts that cannot be kept, and the people
  left out would only find out at reveal.
- **The pairing is the record.** A second match is refused, naming when the first was taken.
  `exchange_assignments` has a unique index on the recipient, so a matcher bug cannot ship a double
  gift; the CHECK forbids self-pairing; `matched_by` records which algorithm produced the row.
- **Before reveal, `mine` answers rather than refuses.** A paired participant gets
  `{recipient: null, revealed: false, reason}` — the honest answer to "whom am I writing for",
  which is *you have not been told yet*. A `403` would say they did something wrong.
- **Counts are public, pairings are not.** `GET /exchanges/{event}` reports participants, matched
  and revealed; it never lists who is paired with whom, even after reveal, because a public page
  that lists every pairing turns a gift exchange into a list.

| Table | Important fields |
|---|---|
| `exchange_terms` | event_id, account (a pseud id), kind (`offers_fandom`/`wants_fandom`/`excludes_pseud`), value, created_at |
| `exchange_assignments` | event_id, giver, recipient, assigned_at, revealed_at, matched_by — PK (event_id, giver), UNIQUE (event_id, recipient) |

No foreign keys, for the §58.3 reason: erasure rekeys an account rather than deleting it, so a
cascade would never fire and a key would turn an erasure into a failed statement.

## Acceptance

- Challenge identities remain hidden until reveal.
- Collection ownership does not bypass permissions.
- Missed deadlines have defined outcomes.
- Withdrawals preserve required audit and attribution history.
- Generated events do not fabricate human sponsorship.
- Wishlist admin markers do not confer ranking advantage.
- An exchange whose maximum matching leaves anybody out answers `422` naming the unmatched, and
  `exchange_assignments` holds no rows afterwards.
- Two runs of the matcher over the same participants in different input order produce the same
  pairing, and a second match is refused with the timestamp of the first.
- A participant reading `mine` before reveal gets `recipient: null` with the reason; the public
  summary never lists a pairing even after reveal.
- Curator picks are attributed.
- Reading challenges grant no gamification rewards.

---

# 19. Milestone 14: Trust, Reports, Quorum, Appeals, Sanctions, and Process Feedback

Priorities 5 and 6 are centered here.

## 19.1 Trust model

Separate:

1. Account reliability TL0–TL6.
2. Scoped expertise.
3. Appointed staff roles.

| Level | Meaning |
|---|---|
| TL0 | New account |
| TL1 | Established participant |
| TL2 | Regular participant |
| TL3 | Reviewed trusted contributor |
| TL4 | Trained steward |
| TL5 | Senior independent reviewer |
| TL6 | Explicitly appointed trustee |

Higher levels require reviewed conduct, not merely point totals. Core publishing and reading remain available at TL0.

**Trust is earned through reviewed conduct.** Advancement requires:

- Time-in-good-standing thresholds.
- Reviewer nomination and quorum approval.
- No active sanctions.
- No pattern of held destructive comments.

Trust is not calculated from XP, post count, kudos received, credits earned, or any activity-volume metric.

**Single-admin mode is the default mode.** An instance with one operator skips quorum for every action: the quorum fields remain in the schema and the audit trail stays complete, but approvals default to the operator. Trust levels TL4–TL6 are opt-in — the levels stay defined and the code exists, but no surface requires them on a small instance. With fewer than two eligible reviewers, the operator decides appeals alone; the independence rule (§19.10) applies to instances large enough to have independence. The modlog (§19.12) is data first: the audit trail exists in the database, and a reader-facing modlog page is optional and off by default.

## 19.2 Effects

Trust may increase rate limits, batch sizes, proposal eligibility, curator eligibility, extension resource ceilings, gift/bounty limits, moderation queue eligibility, wishlist claim priority, invite-code issuance quota.

Trust is also the *safety ramp* of §16.16's demand weight: a week-old account's demand counts for
less, which is the same question §9.7.8 answers for author credits. That is trust used as an input,
never trust computed from an input — no trust level is derived from a demand weight, and no demand
weight grants trust.

It does not automatically grant private-message access or administrator powers.

Credits, ratings, views, posting volume, reading streaks, and marketplace purchases do not buy trust.

## 19.3 Reports

```text
submitted → triaged → investigating → proposal → decision → appealed → closed/reversed
```

Trust may prioritize review; it does not establish guilt. Use account identity privately to prevent multiple pseuds from counting as independent reporters or voters.

Report categories include: spam, harassment, copyright, inappropriate content, positivity violation, safety concern, other.

Reporters can check the status of their own reports (pending, needs_admin, resolved, dismissed).

## 19.4 Quorum defaults

- Routine tag change: two independent approvals.
- High-impact tag or public identity merge: three.
- Routine sanction: proposer plus independent reviewer.
- Permanent ban: three eligible reviewers where staffing permits.
- Appeal: reviewers independent of the original decision.
- Emergency containment: one authorized moderator, followed by review.
- Positivity filter classification override: single moderator; repeated overrides for one account trigger secondary review.
- Metadata correction: two reviewers for shared records.
- Extension approval: three reviewers with permission-review expertise.
- DMCA takedown: single authorized reviewer; counter-notice triggers quorum review.
- Shadowban: two-reviewer minimum with defined expiry.

Preservation releases and significant metadata corrections use explicitly assigned review policies.

## 19.5 Emergency actions

Temporarily hide content, freeze replies, restrict messaging, suspend posting, disable an extension, pause an unsafe importer, escalate the positivity threshold for a work under attack.

Require reason, review deadline, escalation, audit entry.

## 19.6 Sanctions

Sanctions include:

- Warning.
- Rate limit reduction.
- Scoped posting timeout.
- Category or group ban.
- Site-wide temporary suspension.
- Permanent ban.
- Shadowban (see 19.7).

Every sanction records scope, reason, start time, expiry, issuer, review reference, appeal path.

Sanctions do not affect account deletion rights or data export rights.

## 19.7 Shadowban policy

Shadowbans hide a user's content from others without informing the user, used exclusively against confirmed bots, spam operations, and repeat harassment accounts that have evaded prior sanctions.

Constraints:

- Requires two-reviewer quorum minimum.
- Time-limited (default 30 days, renewable through quorum).
- Logged in the audit trail with reason.
- Reviewed automatically at expiry.
- Shadowbanned users retain data export and deletion rights.
- Aggregate shadowban counts appear in the public modlog (not individual identities).
- Never used against users for good-faith rule violations; those get transparent sanctions.

Shadowbans are a last resort against actors who use transparency to game the system. Their use is deliberately constrained.

## 19.8 Bootstrap mode

If only one administrator is available, label single-person decisions honestly. Do not call them quorum. The site can operate in bootstrap mode indefinitely; the administrator makes governance decisions until trusted community moderators exist.

Bootstrap-to-community transition is a deliberate action: appoint initial trusted users, transfer moderation queue access, document policy handoff.

## 19.9 Admin-quorum relationship

The administrator can:

- Set policy that governs quorum decisions.
- Appoint and remove trusted users.
- Override quorum decisions in emergencies (with audit and stated reason).
- Reserve certain decisions to administrator only (marked explicitly).

The administrator should not:

- Routinely override quorum decisions on individual moderation cases.
- Punish moderators for good-faith decisions the administrator disagrees with.
- Curate every moderation queue personally (defeats the purpose).

## 19.10 Ban appeals

Banned users may submit an appeal with a written reason. Appeals go to reviewers independent of the original decision.

Appeal outcomes:

- Uphold ban.
- Reduce sanction.
- Reverse ban.
- Additional information requested.

Appeal decisions are logged in the audit trail. Repeated frivolous appeals may be rate-limited but never blocked entirely.

## 19.11 DMCA notices

Handle takedown requests through a documented workflow:

```text
notice received → validated → targeted content restricted
→ owner notified → counter-notice window → decision → resolved
```

Requirements:

- Notice claimant identity recorded.
- Targeted content is restricted, not deleted (recoverable if reversed).
- Content owner notified with counter-notice option.
- Counter-notices route to quorum review.
- Decisions logged in the modlog with redacted claimant identity.
- Repeat infringers subject to escalating sanctions per policy.
- Fraudulent notices trigger review of the claimant.

Where the instance holds a reference to a work rather than its bytes, a notice is answered by identifying the host and applying this workflow to the listing itself (§30.10), so a reference-only instance is not treated as the infringing party for media it never stored.

DMCA workflow respects legal requirements while preventing abuse of takedown mechanisms for harassment.

## 19.12 Public modlog

Publish redacted decision summaries, not private evidence.

Do not expose hidden pseud linkage, private messages, child-related evidence, reporter identity, source credentials, sensitive search or reading history, positivity classifier scores, individual shadowban targets, DMCA claimant identities.

On a single-admin instance the modlog is the operator's own record, published or not as the operator chooses; nothing in this section obliges a small instance to staff a public page it cannot fill.

## 19.13 Community feedback on moderation process

Process feedback, not popularity-based verdicts.

Eligible participants assess redacted decision summaries for clarity, consistency with published policy, procedural fairness, adequacy of explanation.

Optional participation, aggregation thresholds, anti-brigading controls, no disclosure of private case evidence, no automatic reversal or punishment, no public moderator popularity leaderboard, independent review of persistent process concerns.

Feedback is not a substitute for appeals and is labeled as participant opinion.

## Acceptance

- No self-approval.
- Two pseuds from one account count once.
- Appeals exclude original decision-makers.
- Temporary actions trigger deadlines.
- Public summaries are redacted.
- Process feedback cannot directly impose sanctions.
- Financial activity has no effect on eligibility.
- Bootstrap-to-community transition is auditable.
- Administrator overrides are logged with reason.
- Shadowbans expire automatically without renewal.
- DMCA counter-notices restore content on quorum reversal.
- An account may submit exchange signals at TL1 and may not curate canonical
  metadata below the §19.14 bar.
- A signal carrying a field outside `WorkSignal` is refused by name.

---

## 19.14 Trust bar for canonical curation

The exchange (§11.17) splits trust in two, deliberately: **a low bar to submit,
a high bar to curate.**

- **Submitting a signal requires TL1.** A signal is a claim about a work, not an
  act of authority, and a wrong signal is corrected by the canonical record
  rather than by refusing the submitter. Gating submission above TL1 would gate
  participation, not quality.
- **Curating canonical metadata requires TL3** (§19.2), plus §19.4's
  review requirements: a change to a canonical value that other readers will
  receive is a governance act, and it is held to the governance bar.
- **No configuration lowers either bar.** Both are trust thresholds, and §0.3
  makes trust non-purchasable; a config key that lowered them would be a
  purchased moderation authority wearing a different name.

The asymmetry is the design. If both bars were low, the instance would have a
large supply of uncorrected claims. If both were high, it would have no signals
at all on a young instance, and a canonical record nobody can write is an
endpoint that answers empty. Cheap to participate, expensive to be believed —
that is what makes the canonical layer worth reading.

---

# 20. Milestone 15: Credits, Fair Queues, Bounties, and Billing

Priority 8 is centered here.

## 20.1 Ledger

Balanced entries, not balance mutation without history.

```text
transaction_id
type
idempotency_key
reference
entries[]
created_at
```

Separate earned credits, subscription grants, purchased credits (if enabled), held credits. Balances transactional or derived from verified cached totals.

## 20.2 Job charging

```text
quote → reserve → submit → complete → capture actual charge
```

Failure: release hold or apply documented partial charge.

Quotes cover batch imports, device delivery, conversion, translation, AI features.

## 20.3 Initial credit economy

| Action | Credits | Cap |
|--------|---------|-----|
| Daily login | 5 | 1/day |
| Read a chapter | 1 | 10/day |
| Quick reaction | 1 | 5/day |
| Positive comment (delivered) | 2 | 3/day |
| Constructive review (delivered) | 3 | 1/day |
| Forum post | 1 | 5/day |
| Forum topic | 2 | 2/day |
| Bookmark | 1 | 5/day |
| Import work | 2 | 5/day |
| Import from new source | 10 | 1/day, once per source |
| Mark work finished | 5 | 200/month |
| Finish short work (<10k) | 3 | 200/month |
| Finish long work (>100k) | 10 | 200/month |
| Finish in new fandom | 3 | 200/month |
| Fulfill wishlist item | 15 | 1/day |
| Translation chapter (approved) | 5 | 5/day |
| Quorum vote | 2 | 5/day |
| Author: unique reader per chapter | 1 | 50 readers/day/work |
| Author: reader completion | 5 | Per reader |
| Author: reaction received | 1 | Per reader |
| Author: positive comment received | 2 | Per reader |
| Author: bookmark received | 1 | Per reader |
| Author quality multiplier | Up to 1.8x | Weekly recalc |
| Author demand multiplier (silent) | Up to 1.5x | Weekly recalc |
| Leaderboard 1st place | 50 | Per category per period |
| Leaderboard 2nd–3rd | 25 | Per category per period |
| Leaderboard 4th–10th | 10 | Per category per period |
| Leaderboard participation | 2 | Per category per period |
| Milestone badge | 10–50 | Once per badge |
| Recurring badge | 2–20 | Per award |
| First publication | 20 | Once, abuse-reviewed |
| Accepted challenge completion | 10 | Monthly cap |
| Reviewed mentorship/beta | 10 | Monthly cap |
| Reviewed governance batch | 5 | Per batch |

**Daily action cap:** 50 (free), 75 (Author), 100 (Curator/Patron).

**Author caps:** 100/work/day, 300/author/day, 5,000/author/month.

**Priority job costs remain unchanged from previous spec.**

Reading and import activity earn credits under 9.7, but the metric is never raw volume: completion credits require time-on-page proportional to word count, action credits carry per-action daily caps, and streak length earns no multiplier. Do not reward posting volume, sanctions issued, positive star ratings, or streak length.

| Priority job | Credits |
|---|---:|
| Import priority | 2 base |
| Additional 20-chapter batch | 1 |
| EPUB/HTML/text/Markdown priority | 1 |
| PDF/AZW3/MOBI priority | 3 |
| Send-to-Kindle delivery | 2 |
| Author bibliography batch import | 5 base + 1 per 10 works |
| Author watch (per watched author per month) | 2 |
| Background report | 5 |
| AI translation | Explicit estimate per word count |
| AI summarization | Explicit estimate |
| AI comment classification (per author, monthly quota) | Included with subscription tiers |
| Natural-language search assist | 1 per query |
| Extension execution beyond free ceiling | Variable per plugin |

Standard jobs remain free within fair-use limits.

**Subscription gamification benefits:**

| Tier | Gamification benefit |
|------|---------------------|
| Reader | Daily action cap 50 (same as free). |
| Author | Daily action cap 75. Free streak freeze (1/month). |
| Curator | Daily action cap 100. Free streak freeze (2/month). |
| Patron | Daily action cap 100. Free streak freeze (unlimited). |

## 20.4 Scheduling

Weighted queues with aging. Reserve capacity for standard jobs. Paid demand must not starve free users.

Separate resource classes: a large converter cannot block all small imports; a translation job cannot block all imports.

## 20.5 Bounties

```text
funded → claimed → submitted → accepted → paid
```

Alternatives: `expired | disputed | refunded | canceled`.

Define deadlines, evidence, disputes, and acceptance authority before enabling transfers.

Wishlist items may optionally be funded with a bounty. Non-funded wishlist items remain valid.

A bounty's size buys fulfillment priority for its own request and nothing else: it contributes zero
to its funder's §16.16 demand weight, so money can never become influence over what the instance
asks for next. Before bounties are enabled, the operator states deadlines, evidence, disputes and
acceptance authority (§20.5), and the §16.16 weighting mode is visible on `/api/v1/meta`.

## 20.6 Subscriptions

Optional configurable reference plans:

- **Reader:** €3/month. Higher credit regeneration, larger download quotas, AI translation quota, ad-free supporter status.
- **Author:** €6/month. All Reader benefits plus larger publishing quotas, priority queue slots, AI-assisted comment classification for own works, cross-posting quota.
- **Curator:** €12/month. All Author benefits plus larger extension resource ceilings, priority marketplace review, larger batch import quotas.
- **Patron:** €25/month. All Curator benefits plus custom recognition, direct support channel.

Subscriptions are the standing way to obtain resource-intensive features: AI
translation quota, AI comment classification, send-to-Kindle and export
quotas, batch-import and bibliography quotas, priority job queues, extension
resource ceilings, and author-watch scheduling. One-off heavy needs are bought
with credits (§20.2–20.3); recurring needs belong on a plan. Free tiers keep
every feature reachable in reduced form (§0.3): a subscriber gets more of a
thing, never exclusive access to a thing free users are locked out of
entirely.

No unlimited compute, no purchased trust, no search-ranking advantage, no moderation authority, no positivity filter bypass.

### 20.6.1 Subscription revenue attribution

When the operator enables it, subscription revenue is attributed to authors
by reading time: each subscriber's fee distributes across the authors they
actually read that calendar month, weighted by time spent on their works —
never by word count, which rewards padding. Attribution reuses the
time-on-page infrastructure (§9.7.8, §9.8) and inherits its anti-gaming
thresholds: minimum time-on-page, deduplication within a window, and
exclusion of the subscriber's own works (§9.7.8's self-dealing rules).

Attribution is a Pool A flow (§20.10.1) and is subject to the earnings cap
(§20.10.3) like any other direct attribution.

## 20.7 Marketplace revenue

Paid extensions and themes generate revenue split with developers. Configurable reference split of 85/15 (developer/platform). Operator handles tax and invoicing setup.

Marketplace ratings and reviews do not affect account trust. Popular extensions do not receive preferential trust or moderation authority.

## 20.8 Webhook handling

Signature verification, event-ID storage, idempotency, out-of-order handling, reconciliation.

## 20.9 Work monetization

The platform's own revenue is credits, subscriptions and marketplace fees
(§0.2, §20.6, §20.7). This section gives *authors* a way to be paid for their
work, because a positivity-first archive that funds its infrastructure but not
its writers is asking writers to subsidize everyone else's hobby. It is
optional at every level: an author who never touches it sees nothing, a
billing-disabled instance has nothing to see, and the free core (§0.3) is not
diminished — a reader can always read, comment, appreciate, download within
quotas, and participate without paying anyone.

### 20.9.1 What may be monetized

```text
Work monetization eligibility: original | any-with-assertion | disabled
```

- **`original`** (default where billing is enabled): only works the author
  declares original — no fandom, no derivative basis — may carry a price. The
  declaration is the author's statement on the record, and a work declared
  original that is visibly derivative is a metadata-correction case (§15.11)
  that can lose monetization.
- **`any-with-assertion`**: the operator may allow fanworks to be monetized
  too, but the author must then assert they hold whatever rights their basis
  requires — permission from the original author where the basis demands it.
  The assertion is stored, versioned, and demanded again when the price
  changes. It is a statement of responsibility, not a copyright opinion: the
  instance is not the arbiter of who owns a fandom's characters, and §19.11
  (DMCA) remains the enforcement path when a rights holder disagrees.
- **`disabled`**: no monetization; credit tips (below) still work, because
  they move no money.

Monetizing an imported work (§11) follows the same rule as republishing it: a
source login demonstrates access, not permission. An imported work is never
monetizable in `original` mode at all.

### 20.9.2 Models

```text
Model: tips | early_access | purchase | patronage
```

- **Tips.** A reader sends the author money or credits. No unlock, no quid pro
  quo. Money tips land in the author's earnings ledger; credit tips transfer
  credits between wallets (§20.1) and are never convertible to money by the
  platform — credits are a community currency, and mixing them into payouts
  would turn every gamification rule into a money rule.
- **Early access.** A chapter carries a `public_at` moment later than its
  publication. Any reader may pay — or hold an active patronage — to read it
  now; at `public_at` it becomes free to everyone, permanently. Nothing is
  ever locked retroactively: a reader who read a chapter free keeps access to
  it even if the author later prices the work. This is the model that fits an
  archive built on scheduled publishing (§8.5): the author writes, supporters
  read early, the archive stays open.
- **Purchase.** One payment unlocks a complete work, or its future chapters,
  for that reader. A work later made free does not refund its purchasers and
  owes them nothing except the permanence of their access.
- **Patronage.** A recurring monthly pledge to an author, cancelable at any
  time, granting access to that author's early-access and purchased works
  while active. Patronage is between reader and author: it buys no platform
  entitlements, no badge outside the badge catalog, no trust (§19.1), and no
  ranking.

Every priced work remains fully eligible, filterable and searchable. A reader
who has not paid sees the work's complete public metadata — title, summary,
tags, content notes, length, reviews — and an honest paywall state on the
body, never a truncated teaser unless the author publishes one as a real
chapter.

### 20.9.3 Money rules

- **Separate ledgers.** Author earnings are money, accounted per author and
  paid out through the payment processor's payout flow. They never touch the
  credit ledger (§20.1), and the platform never converts credits to money in
  an author's favor. Tax, invoicing and payout compliance are the operator's
  setup, as §20.7 states for the marketplace.
- **Split.** A configurable platform fee applies to money payments — default
  85/15 in the author's favor — stated on every price the reader sees.
- **Refunds.** A reader may request a refund within a bounded window for a
  purchase whose content failed eligibility (§7.6) or was withdrawn unread;
  otherwise refunds are the author's decision through a defined flow.
  Chargebacks follow the processor's rules and suspend the entitlement
  pending resolution.
- **Entitlements are durable.** A purchase or active patronage is recorded as
  an entitlement bound to the account, surviving pseud renames, pseud
  switching (§7.2), and the work's later move between priced and free. Access
  checks read entitlements server-side like every other policy (§3.6).
- **No self-dealing.** The same-account pseud rules (§9.7.8) apply: purchases
  and tips between pseuds of one account are refused, and author earnings
  never accrue from the author's own reading.
- **Paid changes nothing social.** A paying reader's comments pass the
  positivity filter (§12.1) like anyone's; a paid work's ranking treatment is
  identical to a free work's. "Monetized" is a facet a reader may filter on,
  shown honestly, never a boost: no surface sorts or recommends by price or
  by earnings.
- **Privacy.** Purchases, tips and patronages are pseud-private (§3.7). A
  public supporters list exists only if the reader opts in, and an author sees
  totals, never a supporter roster they could expose.
- **Foundational protections hold.** Monetization purchases no trust, no
  moderation authority, no ranking (§0.3, §1.5). A paid work passes the same
  eligibility, age policy, content-note and rating-check requirements (§15.11)
  as a free one.

| Table | Important fields |
|---|---|
| `work_pricing` | work_id, model, price_minor, currency, public_at_offset, enabled, version |
| `work_entitlements` | account_id, work_id, kind, source_payment_id, granted_at, expires_at |
| `author_earnings_ledger` | author_account_id, amount_minor, currency, kind, payment_id, idempotency_key |
| `payouts` | author_account_id, amount_minor, currency, processor_reference, status, initiated_at |
| `monetization_assertions` | work_id, assertion_kind, policy_version, accepted_at, revoked_at |
| `work_ai_declarations` | work_id, declaration, declared_at, revised_at |

```text
POST   /api/v1/works/:id/pricing
DELETE /api/v1/works/:id/pricing
PUT    /api/v1/works/:id/ai-declaration
POST   /api/v1/works/:id/purchase
POST   /api/v1/works/:id/tips
GET    /api/v1/me/entitlements
GET    /api/v1/me/earnings
POST   /api/v1/me/payouts
GET    /api/v1/admin/monetization
```

### 20.9.4 AI content declaration

Every work carries an AI-usage declaration, set by its author and required
before monetization is enabled on the work:

```text
ai_content_declaration: none | assisted | co-written | generated
```

- **`none`** — no AI assistance.
- **`assisted`** — grammar, brainstorming, research only.
- **`co-written`** — substantial AI-generated text, human-directed.
- **`generated`** — primarily AI-generated.

The declaration is the author's statement on the record, versioned and
audited like the monetization assertions (§20.9.1). A false declaration is
a sanctionable offense escalating to permanent monetization ban (§19.6),
decided by quorum — a classifier may flag suspected undeclared AI for
review under §34.5's signals-never-verdicts contract, never decide it.

The declaration sets the work's Pool B multiplier (§20.10.4): `none` and
`assisted` at 1.0, `co-written` at 0.3, `generated` at 0 (Pool
B-ineligible). `generated` works remain fully available and eligible for
Pool A — tips and subscription attribution from readers who choose to read
them — because this is an economic boundary, not a content gate. The
declaration is displayed on the work page and exported with the work.

### 20.9.5 Processor fees

Every monetary transaction records the fee the payment processor deducted
(`payment_events.processor_fee_minor`). Pool calculations run on amounts
**after** processor fees: a €10 subscription with a €1.50 processor fee
contributes €8.50 to the pools (§20.10). The fee range actually paid over
the trailing 90 days is published on `/api/v1/meta` (§20.10.7) so the
solidarity arithmetic is transparent about what processing costs.

## 20.10 Redistribution floor

Author-bound revenue is split into two pools with different rules. The
per-flow split is configurable instance parameter, published on
`/api/v1/meta`, and changes require 90 days' public notice. The floor is
optional in the same way §20.9 is: a billing-disabled instance has none of
it, and an author who never monetizes sees nothing.

### 20.10.1 Pool A — direct attribution

Money with an obvious owner: tips to a named author, subscription revenue
attributed by reading time (§20.6.1), bounty payouts, marketplace sales.
Flows to the named author, subject to the cap (§20.10.3).

### 20.10.2 Pool B — solidarity pool

The overflow from the cap (§20.10.3) plus each revenue flow's Pool B
contribution (§20.10.6). Distributed to eligible authors by a
quality-weighted formula (§20.10.4). Pool B is money, never credits: it
enters the earnings ledger (§20.9.3) like any other author earnings and
respects the same separate-ledgers rule.

### 20.10.3 The cap

The cap applies to Pool A only. Money above the graduated bands spills into
Pool B; the author still receives their own Pool B share, because the cap
never excludes anyone from solidarity.

The reference point is the **active-earner median**: the median Pool A
income of authors who earned any Pool A income this month — not the median
of everyone who ever posted. The multiplier is a configurable instance
parameter (default 10), calculated over a trailing 3-month window to smooth
spikes and defeat month-end dumping:

```text
cap = cap_multiplier × median(active-earner Pool A income, trailing 3 months)
```

The cap is soft and graduated — a damper, not a cliff:

| Pool A income band | Author keeps | Spills to Pool B |
|---|---|---|
| up to 5× median | 100% | 0% |
| 5× – 10× median | 50% of the amount in this band | 50% |
| above 10× median | 0% | 100% |

Worked example (illustrative numbers): median €10, multiplier 10. An author
whose Pool A attribution is €60 keeps the first €50 (up to 5×) plus 50% of
the next €10 — €55 total — and €5 spills to Pool B.

The current median, cap value, overflow amount and the number of authors at
the cap are published (§20.10.7).

### 20.10.4 Pool B distribution

Pool B distributes proportionally to a per-author **quality score**, never
by word count, chapter count, or work count. An author with one excellent
oneshot can out-earn an author posting 50k words of mediocre content per
month. The quality score (0.0–1.0) is a weighted composite of signals the
platform already tracks (§9.7.4, §9.8):

```text
quality_score = 0.30 × completion_rate
             + 0.20 × reread_rate
             + 0.20 × positive_feedback_density
             + 0.15 × bookmark_rate
             + 0.10 × long_tail_engagement
             + 0.05 × reader_diversity
```

Each signal is normalized to 0.0–1.0 over the trailing 90 days. Reader
diversity counts distinct readers weighted by trust level (§19.1), so
farmed reads from throwaway accounts carry near-zero weight. The weights
are operator configuration, published on `/api/v1/meta`, changeable with
90 days' notice.

An author's Pool B share for a period:

```text
share = (quality_score × attributed_reading_time × ai_multiplier)
        / Σ(eligible authors: quality_score × attributed_reading_time × ai_multiplier)
```

AI content multipliers (§20.9.4) apply per work: a `generated` work
contributes nothing; a `co-written` work contributes at 0.3×. Pool B is
recalculated monthly and paid out on the same cadence as Pool A.

### 20.10.5 Eligibility floor

To receive Pool B distributions, an author must meet all of:

- At least one work with N distinct readers (N scales with instance size;
  default 20).
- Account age ≥ 30 days.
- Trust level ≥ TL1 (§19.1) — earned, never purchased (§0.3).
- Not currently under sanction (§19.6).
- No unresolved suspected-undeclared-AI flag on their works (§20.9.4).

The floor is fraud prevention, not gatekeeping: it exists so Pool B funds
real new authors rather than throwaway accounts. An excluded author sees
the reason and what would change it.

Authors opt into monetization per pseud (§7.2, §20.9):

- Pool A only (tips and subscription attribution, no solidarity).
- Pool A + Pool B (default).
- Donate their Pool B share back to the pool.
- Fully opt out (works remain available; no money flows).

### 20.10.6 Platform economics

All splits are configurable and published on `/api/v1/meta`:

| Flow | Platform cut | Pool B contribution | Author share (Pool A) |
|---|---|---|---|
| Subscriptions | 15% infrastructure | 15% | 70% |
| Tips | 5% | 10% | 85% |
| Bounties | 10% | — | 90% |
| Marketplace | 8% | 7% | 85% |
| Job fees (TTS/translation) | cost + 20% margin | split platform/Pool B | — |

The platform cut covers hosting, moderation, legal, and processor fees —
which for adult-content-compatible processors run far higher than
mainstream card rates (§2.2, §20.9.5). Quarterly financials are published;
surplus flows to Pool B by default unless the operator retains it as
reserve, disclosed.

### 20.10.7 Transparency

`/api/v1/meta` and a public dashboard publish:

- Total revenue this period, broken down by source.
- Total Pool A and Pool B sizes.
- Current active-earner median and cap value.
- Number of authors receiving Pool A, Pool B, both, neither.
- An anonymized distribution histogram: €0–10, €10–50, €50–200, €200–500,
  €500+.
- Platform infrastructure costs.
- The quality signal weights — the actual formula (§20.10.4).
- The processor fee range actually paid, trailing 90 days (§20.9.5).
- The Pool A/B split parameters and cap multiplier, with pending changes
  and their effective dates.
- The payment processor adapter's name — never credentials or account
  details.

**Never published:** individual author earnings, individual reader
activity, per-work revenue, supporter identities (§20.9.3's privacy rule).

### 20.10.8 Payout mechanics

- Minimum payout €20; below it the balance rolls forward.
- Monthly payouts through the instance's payment processor adapter, on the
  earnings ledger's payout flow (§20.9.3).
- Full ledger transparency to the author: every read, every attribution,
  every calculation is visible in their own earnings view.
- Payouts remain the operator's compliance surface (§20.9.3).

### 20.10.9 Tables

| Table | Important fields |
|---|---|
| `pool_b_distributions` | period_start, period_end, author_account_id, amount_minor, currency, quality_score, attributed_reading_time_seconds, ai_multiplier, idempotency_key |
| `monetization_period_summaries` | period_start, period_end, pool_a_total_minor, pool_b_total_minor, active_earner_median_minor, cap_value_minor, authors_in_pool_a, authors_in_pool_b, authors_capped, processor_fee_min_minor, processor_fee_max_minor |
| `work_ai_declarations` | work_id, declaration, declared_at, revised_at |

`payment_events` gains `processor_fee_minor` (§20.9.5). Migration 0049,
both dialects, following the §20.9.3 table conventions.

### 20.10.10 Acceptance

- An author earning 6× the median keeps 5× plus 50% of the band above it;
  the rest spills to Pool B (worked example: median €10, income €60 →
  keeps €55, €5 spills).
- Pool B distribution is quality-weighted, not volume-weighted: an author
  with one high-completion oneshot out-earns an author with five
  low-completion works despite fewer total reads.
- A `generated` work earns its author Pool A (tips, subscription
  attribution) and contributes nothing to Pool B.
- A `co-written` work's contribution to the Pool B numerator is multiplied
  by 0.3.
- Subscription revenue attributes by reading time: 30 minutes on author X
  and 10 on author Y splits the attributed fee 75/25.
- Processor fees are deducted before pool math: €10 with a €1.50 fee
  contributes €8.50.
- The eligibility floor excludes a 15-day-old TL0 account, and shows the
  author why.
- Self-dealing rules (§9.7.8) hold: same-account pseud tips are refused and
  an author's own reading never attributes subscription revenue to them.
- `/api/v1/meta` shows median, cap, pool sizes, fee range, weights, and
  pending parameter changes with effective dates.

## Acceptance

- Concurrent spending cannot overdraw.
- Retried webhooks do not duplicate grants.
- Failed jobs release holds.
- Standard jobs execute under paid load.
- Billing-disabled operation retains the core archive.
- Credits and monetary marketplace revenue remain distinct ledgers.
- Subscription tiers do not grant ranking, trust, or moderation authority.
- Wishlist bounties escrow correctly.
- Pool B is money on the earnings ledger, never credits; the credit ledger is untouched by redistribution.

---

# 21. Milestone 16: Marketplace, Extension Isolation, Webhooks, and Gallery Mechanics

Priority 1 (customization) is centered here.

## 21.1 Manifest

```text
id
version
category
entrypoint
required_host_api_version
permissions
resource_limits
supported_surfaces
license
network_allowlist
pricing (free | paid)
```

## 21.2 Categories

- Reader widgets.
- Dashboard widgets.
- Themes and layout presets.
- Recommendation engines.
- Declarative recipes.
- Search helpers.
- Writing tools.
- Challenge variants.
- Positivity filter rules extensions.
- Mood tag extensions.
- Fandom landing page templates.
- Integrations.
- Source adapters (§55).

This list is now a type — `Category` in `darkhold-domain::extension` — because
§55 needed somewhere to put `source_adapters` and §21.6's gallery and §55.2's
submission path both branch on it. A `&'static str` compared by hand is where the
two would drift.

## 21.3 Capabilities

Examples: public metadata, selected preferences, user-selected draft, approved network domains, specific widget slots, mood classification, comment classification suggestions (never final classification without moderator review).

No implicit access to all drafts, messages, hidden pseud linkage, administrator taste profiles, arbitrary network destinations, source credentials, private feedback queues.

## 21.4 WASM execution

Use `wasmi` initially.

Enforce fuel, memory ceilings, output limits, host-call limits, bounded concurrency, process isolation where practical, worker termination for hard wall-clock limits, host-I/O timeouts.

Trust and subscription tiers change resource ceilings, not permissions.

Reference memory tiers:

```text
TL0 free 16 MiB
TL1 free 24 MiB
TL2 free 32 MiB
TL3 free 48 MiB
TL4 free 64 MiB
TL5 free 96 MiB
TL6 free 128 MiB

Reader subscription: +16 MiB
Author subscription: +32 MiB
Curator subscription: +64 MiB
```

Benchmark fuel rather than assuming direct milliseconds conversion.

## 21.5 Review workflow

```text
submitted → automated checks → permission review → security review
→ independent quorum approval → published
```

New permissions require renewed user consent. Provide emergency revocation and rollback.

Free extensions and paid extensions follow the same review process. Paid status never bypasses security review.

## 21.6 Gallery mechanics

Idempotent installation, one active installation per package and pseud scope unless explicitly designed otherwise, version pinning and update policy, uninstall, optional star rating and written review (subject to positivity filter for extension developers), review reporting, install counts with documented semantics, remix/fork lineage, license compatibility checks, attribution preservation.

Forking does not bypass review or copy user grants.

Do not inflate install counts through reinstalls or expose individual installation histories publicly.

## 21.7 Themes and layout safety

Tokens, constrained layout slots, scoped styling. Preview, reset, safe mode, accessibility checks, protected security and recovery controls.

Custom CSS is sandboxed:

- No `url()` to external origins (all resources must be inline or from approved storage).
- No `@import` from untrusted sources.
- No CSS exfiltration vectors (attribute selectors + external URLs).
- No arbitrary JavaScript through style attributes.

Themes cannot hide the positivity filter status, the feedback delivery mechanism, safety controls, or the extension management interface.

## 21.8 Webhooks

User-facing webhooks let extensions and integrations react to events:

- Per-pseud subscription with scoped events.
- Signed payloads with rotating secrets.
- Rate limits per subscription.
- Retry with exponential backoff and dead-letter after bounded attempts.
- Failed webhook subscriptions auto-disable after threshold.
- Webhook payloads respect the same privacy classification as API responses.
- Never include destructive comment content, source credentials, or hidden pseud linkage.

Webhooks are configured under `/settings/webhooks` per pseud.

## 21.9 Paid marketplace

Separate from credits: purchases, entitlements, refunds, developer revenue accounting, optional processor-backed payouts, configurable reference split of 85/15, operator tax/invoicing setup.

## Acceptance

- Infinite loops terminate.
- Memory excess fails safely.
- Host APIs enforce permission denial.
- Revoked packages stop running.
- Uninstall removes grants.
- Reset remains accessible after a broken theme.
- Forks preserve attribution and request their own grants.
- Custom engines and recipes honor opt-out.
- Extension reviews subject to the same positivity filter as work reviews.
- Subscription tier changes affect resource ceilings without opening new permissions.
- CSS cannot exfiltrate data through selector patterns.
- Webhook failures do not affect application performance.

---

# 22. Milestone 17: Translation Pipeline

Priority 7 is centered here.

## 22.1 Scope

Two layers:

1. **Interface translation:** all UI chrome, help text, error messages, documentation. Human-reviewed message catalogs. Established in Milestone 1.
2. **Content translation:** works, comments, forum posts, summaries, tags. On-demand AI with human review queue.

## 22.2 Content translation flow

```text
requested → generated/imported → private draft
→ submitted for review → changes_requested/approved/rejected → published
```

Requirements:

- Record source work and revision.
- Preserve attribution.
- Record translation permission basis.
- Distinguish human, machine-assisted, and machine-generated translation.
- Reviewer expertise scoped by language.
- Edits and decisions versioned.
- Source updates mark potentially stale translations.
- Publication requires permission and authorized approval.

A curator's approval is a quality/workflow decision, not a grant of copyright permission.

## 22.3 Cost model

Content translation costs credits per word. Reader subscription tier includes a monthly translation quota. Costs quoted before job submission with cancellation option.

Reader-initiated private translation (translating for personal reading only) uses a lighter workflow but still costs credits and respects permission. Private translations are never published without going through the review workflow.

## 22.4 Permission handling

Author of the original work controls whether translations may be published on Darkhold. Options:

- No translation.
- Translation with author approval required.
- Translation permitted, review by community only.
- Translation permitted, machine-translated versions marked as such.

Imported works follow the original source's stated permission where available. Ambiguous cases default to review-required.

## 22.5 AI overrides human

Human translations always take precedence over AI translations of the same work in the same language. When a human translation exists, AI translation is disabled for that work-language pair unless explicitly requested for comparison.

## 22.6 Machine-translation labeling

Machine-translated content is clearly labeled at the work level, chapter level, and in metadata. Original language is preserved and always accessible. Machine translations do not replace the original.

## 22.7 Translation memory

Translation memory improves consistency and reduces cost:

- Per-translator memory is private by default.
- Translators may opt in to shared memory for their approved translations.
- Shared memory entries are scoped by language pair and domain (fandom).
- Shared memory never leaks private content (only approved published translations contribute).
- Users can query their own memory and browse shared memory in their language pair.
- Memory contributions are attributed.

## 22.8 Translation of comments and forum posts

Optional per-user setting: "Translate comments in languages I don't read." Uses cached translations shared across readers to reduce cost. Does not create a public "translated comment" — the translation is a rendering, not stored as a work.

## 22.9 Translation incentives

Human translators receive credits for approved translations (Milestone 15). Translators appear in the people directory as translators. Translation quality contributes to their reliability trust signal.

## 22.10 Translation search

Readers can search across all languages, filtered to their preferred reading languages. Translated works appear alongside originals with clear labeling. Search-language settings independent from interface-language settings.

## 22.11 AI cost controls

Cost estimation (§22.3) tells a requester what a job will cost. These are the ceilings that stop one requester, or one batch, from consuming an instance's month.

Budgets are separate per task class — translation, classification, summarization, search assist, transcription (§30.8) — because an instance may be willing to spend on one and not another, and a single pooled budget lets the cheapest-running task starve the one the operator actually cares about.

- **Per-account daily and monthly spend caps**, independent of the credit balance. A subscriber with a large balance still meets the cap, and the cap is on AI spend rather than on credits, so buying credits cannot raise it.
- **An instance-wide monthly budget** set by the administrator, with alerts at configurable thresholds (default 50%, 80%, 100%) delivered through §24.12.
- **Behavior at each threshold is stated and configurable**, with the honest default: at the soft threshold new jobs queue with the reason shown, and at the ceiling they are refused with an explanation and an estimate of when the budget resets. **A job already running is never killed mid-flight by a threshold it was admitted under.**
- **Cost is estimated before admission, and admission is what reserves it.** Two jobs admitted against the same remaining budget must not both be accepted; the reservation is the concurrency control (§3.4).
- **A job over a configurable cost threshold requires a second, explicit confirmation** naming the estimate, per job rather than as a standing consent.
- **The rules-only fallback is explicit:** when the classification budget is exhausted the positivity filter (§12.1) continues on its deterministic rules rather than failing open or refusing to accept comments, and the degraded state is visible to moderators.
- **Every AI feature has a configured provider and a configured absence.** With no provider, or with the budget exhausted, each task class degrades to a named non-AI behavior — search falls back to structured search (§23.8), summarization is absent, transcription is absent — and nothing silently returns an empty result as though it had run.
- Spend is reported per account, per task class and per provider, and the report distinguishes a quote from an actual charge.

## Acceptance

- Interface fully translated in initial locales.
- Content translation requires explicit request and permission check.
- Cost quoted before submission.
- Human translation cannot be silently replaced by AI.
- Machine translation labeled in every surface.
- Translation review does not grant copyright permission.
- Private reader translations do not become public without explicit publication.
- Translator credit awards are auditable.
- Shared translation memory contains only opted-in approved content.

---

# 23. Milestone 18: Public API, Bots, Feeds, Push, Federation, and AI Providers

## 23.1 Public developer API

The application API is a supported interface, not an internal detail.

Deliver: OpenAPI specification, interactive documentation, scoped tokens, explicit acting pseud, cursor pagination, rate-limit documentation and response headers, idempotency conventions, versioning and deprecation policy, example clients, error-code reference, security reporting guidance.

Publish only supported endpoints. Administrative and experimental APIs are marked separately.

Third-party tools receive the same authorization, content, privacy, and rate-limit checks as the frontend.

## 23.2 Chat bots as thin REST clients

Bot-client framework and reference adapters for Discord, Telegram, Matrix.

The port source is the FicNexus-era `fanfic-archivist-bot` repository: its
platform-neutral core (commands, pagination cache, token store, per-platform
render matrix) is rewritten against `/api/v1` — the bot stays a thin REST
client and never touches this database. Discord, Telegram and Matrix port
first; IRC, Slack and Fediverse adapters follow the same core.

Each adapter gets separate fixture and live-verification status.

Supported initial actions: search eligible public works, fetch public metadata, start an authorized private import, check job status, request a permitted export, save a bookmark, return a link to continue on Darkhold, send appreciation to authors.

Linking:

```text
bot issues short-lived linking challenge → user opens Darkhold
→ signs in on Darkhold only → selects pseud and scopes → confirms
→ bot receives revocable limited authorization
```

Bots never receive the user's Darkhold password.

Security: tokens stored securely by the bot deployment, no private library results in public channels, private actions require private delivery or Darkhold link, destination/channel context checked before every response, revocation and unlinking, explicit disclosure that the chat provider receives submitted messages.

## 23.3 Notifications

```text
domain event → notification eligibility → in-app record → optional email/push job
```

Apply privacy, rating, and positivity restrictions before generating text and again where necessary before delayed delivery.

Support: mention alerts, replies (positive only by default), source-update notices, credential expiry, batch completion, digests, delivery failures, positive feedback received, cheer received, wishlist fulfillment, saved-search alerts (§14.2), and subscriptions: a reader may subscribe to a work, a series, a collection, a fandom or an author and receive a notification when eligible new content appears. Subscriptions are the notification-bearing form of a follow: per-pseud, private, pausable, and bounded in delivery frequency by the same digest and quiet-period machinery as every other notification. A subscription never exposes the subscriber: the subscribed author sees a subscriber count, never a list, and the count itself is display-optional.

## 23.4 Push

Request permission after relevant user action, store subscriptions per device, remove invalid subscriptions, generic lock-screen text by default, best-effort delivery, no sensitive excerpts by default.

## 23.5 RSS, Atom, OPDS, and sitemaps

Public feeds, scoped revocable private feeds, OPDS catalogs with eligible download links, documented token rotation and revocation.

Never log private feed tokens. Private feed URLs are bearer secrets and require explicit disclosure.

XML sitemap for search engine indexing includes only public, eligible content. Private, unlisted, and restricted works are never included. Sitemap generation respects the same eligibility rules as public browsing.

## 23.6 ActivityPub

Initial scope: public opted-in pseud actors, follow/unfollow, work announcements, updates, deletion notices.

Signature verification, retry, replay and abuse controls, SSRF defenses, remote actor cache, instance blocks, opt-out and deletion documentation.

Do not federate private imports, reading history, hidden account linkage, private ratings, or held comments.

Explain that remote copies may persist after deletion notice.

## 23.7 AI provider interface

Tasks: translation, summarization, grammar assistance, prompt assistance, embeddings, optional metadata suggestions, comment classification, optional natural-language search assistance.

Supported providers include Ollama, OpenAI-compatible APIs, and custom adapters. Administrator selects providers per task. Users may opt out of specific providers.

Requirements: disabled without configuration, explicit private-text consent, quoted costs, cancellation, no automatic publication, generated output distinguished from author text, same permissions and exclusions as ordinary search, provider-specific retention and data-use disclosure.

## 23.8 Natural-language search assist

Optional AI-assisted search parsing:

- User types a natural-language query.
- AI parses into the typed search AST (Milestone 15).
- The parsed AST is displayed to the user for review before execution.
- The user can edit the AST or execute as-is.
- Search results always come from the AST, never directly from AI generation.
- Costs credits per query.
- Requires an AI provider to be configured.
- Falls back to structured search if unavailable.

The AI never bypasses permission checks, since the AST always runs through standard search. Silent misinterpretation is mitigated by showing the parsed AST before execution.

## 23.9 Fic trailers, mood boards, and rich sharing

Authors create visual/aesthetic pages for their works: images, playlists, quotes. Displayed as an optional tab on the work page.

Open Graph, Twitter/X cards, and embed previews for every public **eligible** work URL with title, author, summary, fandom, cover image (§31.1).

Cover images use content-addressed storage, permission checks, and size limits.

## 23.10 Federation beyond announcements

§23.6 federates follows and announcements. These are the cross-instance capabilities that need the data model to be right before they can be built, recorded now so that a later milestone does not have to reshape what exists.

- **Cross-instance search:** a reader searches a peer's public corpus from this instance through a federated query protocol rather than by scraping the peer's search pages. Results carry the peer's identity, are labeled as remote, and obey the peer's own eligibility decisions, which this instance cannot override.
- **Cross-instance wishlists:** a wish (§18.5) may be published to peers, and a fulfillment from elsewhere records which instance it came from and links back. A wish is never silently claimed on an instance the wisher does not use.
- **Shared tag canonicalization:** canonical forms of fandom, character and relationship names (§15.11) may be exchanged between peers as proposals, applied by an instance's own quorum, and never imposed. A peer's canonicalization is a suggestion with provenance attached.
- **Instance trust relationships:** an instance may declare another trusted, blocked or limited, with the same block semantics a user has (§7.5) at instance scope. Blocking an instance stops federation with it and is recorded publicly enough that a reader can see why a remote instance's content is absent.
- **Transfer manifests between instances:** a preservation batch (§11.11) may name a peer as its source together with the peer's own record of permission, so attribution survives the transfer.

Everything here is deferred. What this section fixes is the shape: identity, provenance and permission travel with federated records, and no instance's policy, moderation decision or canonicalization is overridden by a peer's.

## 23.11 Compatibility surfaces

None ships, and this section fixes the shape for the same reason §23.10 does: so that the first one to be wanted is built as a surface with a boundary rather than as a second API quietly growing inside the first.

A compatibility surface is an interface that exists to look like something else — another service's API, so that a client written for it can be pointed here, or a retiring instance's interface, so that its readers can be moved. This instance has no such clients to keep working, which makes one a liability rather than a courtesy: it pins this project to a shape its own design did not choose, and that shape then has to be carried forward.

If one is ever needed, it must take this shape:

- **Separate, and named as such.** Its own route prefix, its own handler module, its own documentation. It is never this application's API wearing a different hat, and it never changes §3.3's envelope: a caller wanting a legacy payload shape gets it on the legacy prefix and nowhere else.
- **Provenance-marked.** Every response says which surface answered, so a client can tell the emulation from the real interface and a reader is never shown a number this instance did not compute.
- **Contract-pinned by test.** Whatever is being reproduced — an identifier derivation, a field mapping, a payload shape, a slug — is pinned by a test that reproduces the original algorithm, not by a comment asserting equivalence.
- **Incompatibilities documented as known.** Differences are listed where the surface lives and are part of that surface's specification rather than defects for a user to discover. A surface that is faithful except for the parts it names is usable; one that is silently unfaithful is a trap.
- **No privileged path.** It passes the same authorization, eligibility, privacy and rate-limit checks as any other request (§23.1). Compatibility is not an exemption, and standing in for another service does not make its callers trusted.
- **Deletable.** Nothing in the instance depends on it, so removing it removes the surface and nothing else.

An instance may decline to run any compatibility surface. The default is that none is configured, and an instance that runs none is complete rather than degraded.

- API examples execute against test instances.
- Token revocation affects bots promptly.
- Public channels never receive private results through fallback behavior.
- Feed restrictions match reader restrictions.
- Delayed notifications recheck access and positivity.
- AI-disabled operation remains complete.
- Federation does not leak held comments.
- Sharing cards render for public eligible works only.
- Natural-language search shows parsed AST before execution.
- Sitemap excludes private and restricted content.
- A compatibility surface, where configured, answers only on its own prefix, carries its documented incompatibilities, and passes the same checks as any other request.

---

# 24. Milestone 19: Administration, Statistics, Abuse Defense, Privacy, and Operations

## 24.1 Administration routes

```text
/admin
/admin/users
/admin/policies
/admin/discovery
/admin/importers
/admin/import-batches
/admin/preservation
/admin/jobs
/admin/storage
/admin/retention
/admin/metadata
/admin/positivity
/admin/translations
/admin/billing
/admin/extensions
/admin/federation
/admin/analytics
/admin/abuse
/admin/audit
/admin/health
/admin/backups
/admin/quorum
/admin/registration
/admin/flags
/admin/dmca
/admin/media
/admin/sharing
/admin/alerts
/admin/succession
```

Show memory and disk pressure, job backlog, failed imports, source incidents, converter availability, backup age, moderation backlog, positivity queue depth, translation queue depth, database health, integration status, search index lag, credential-expiry counts without secret details, retention and deletion backlog, registration application backlog, active shadowbans.

Ordinary dashboards do not expose individual reading histories.

## 24.2 Public statistics

Provide `/stats` with eligible aggregate metrics:

- Public works.
- Public chapters and words.
- New public works by period.
- Public appreciation counts.
- Explicitly public bookmark counts.
- Aggregate eligible views.
- Active public contributors (documented definition).
- Source support status and public incidents.
- Positive feedback delivered (aggregate).
- Translation coverage by language.

Do not count private imports as public archive holdings. Public "works read" metrics require separately permitted aggregate input, cohort suppression, clear definitions.

Each metric documents definition, refresh interval, coverage, exclusions, approximation, retention. Suppress small or sensitive cohorts.

## 24.3 Privacy-preserving usage analytics

First-party aggregate analytics without third-party tracking by default.

Separate product metrics, security logs, personal reading statistics, recommendation learning.

Potential metrics: approximate DAU/WAU/MAU, active versus view-only sessions, aggregate action timelines, import success rate, search success rate, export completion, offline-download failures, positivity filter accuracy metrics, translation completion rates, endpoint usage aggregates.

Rules: do not call IP addresses or persistent identifiers "non-PII", avoid cross-site identifiers and browser fingerprinting, use short-lived or rotating identifiers where needed, establish applicable legal basis, apply consent where required, document estimation limits, never retain raw search queries or reading paths merely to produce broad counts.

## 24.4 Abuse dashboard

Restrict detailed security telemetry to authorized security staff.

Show request bursts, failed-authentication bursts, expensive-operation rates, export-to-request ratios, source-domain pressure, repeated limit violations, temporary mitigations and expiry, repeated held-comment authors, extension resource abusers, active shadowbans.

IP addresses and related identifiers are personal/security data: short retention, access audit, masked ordinary display, justified reveal, no public leaderboard of addresses.

## 24.5 Layered abuse defense

Required baseline: resource-specific rate limits, account/client/network layers, concurrency limits, upload and extraction limits, session and token controls, source throttling, anomaly alerts.

Optional escalating controls: accessible honeypots, form-timing signals, targeted proof-of-work for registration and login only, targeted browser challenges, manual review or alternative verification.

These signals must not alone establish abuse.

Do not: block solely because JavaScript is disabled, treat assistive technology as automation, blanket-block headless browsers, require expensive proof-of-work for ordinary reading or browsing, penalize shared NAT users through a single narrow global IP bucket, use invasive fingerprinting by default.

Every challenge needs an accessible fallback and a way to recover from false positives.

## 24.6 A/B testing

Feature variant testing is available but constrained:

- Never test safety, privacy, or moderation features.
- Users are informed that experiments are running (in site policy).
- Opt-out is available in settings.
- Individual assignment is not exposed to the user.
- Experiments have defined start, end, and success metrics.
- Results are documented internally.
- Sensitive features (age policy, content eligibility, credentials) are excluded.

A/B testing is an administrative tool, not a user-facing feature.

## 24.7 Data export

Export account settings, pseuds, authored works, private library metadata, permitted private content copies, bookmarks and notes, ratings and reviews, history and personal statistics, saved views and recipes, relevant messages, credit history, consent and authorization records, extension installations, watches.

Exclude plaintext source credentials, active session secrets, API tokens, private feed tokens.

Use a job and expiring authenticated download.

## 24.8 Deletion

Distinguish account, pseud, work, eligible work orphaning, private library copy, source credential, history, rating/review, integration authorization, local offline data, extension purchase.

Document retention exceptions and backup expiry.

Deletion propagates to search indexes, recommendation signals, caches, pending notifications, derived personal statistics, blob references, integration grants, held comments authored by the deleted account.

Shared physical blobs remain only while valid references or documented cache retention justify them.

## 24.9 Backups

SQLite: backup API or consistent snapshot. Do not copy only the main live database while ignoring WAL state.

PostgreSQL: supported backup tooling, file-storage consistency strategy.

Include encrypted-secret recovery planning. Operators must understand whether restoring a database without encryption keys makes source credentials unrecoverable.

Restore tests read restored works and validate private-library authorization.

## 24.10 Upgrades

```text
check compatibility → maintenance/coordination → backup
→ install verified executable → migrate → health check → resume
```

Do not assume replacing the binary reverses migrations.

Include database schema compatibility, search reindex requirements, IndexedDB migration compatibility, extension host API compatibility, recipe/query AST migration, encryption-key version support, positivity classifier version compatibility.

## 24.11 Succession, caretaker mode, and break-glass

A self-hosted instance with one administrator is one absence away from being unadministrable. The mechanism is documented, sealed, and deliberately awkward to use.

- **A designated successor** is named by the administrator from accounts at or above a configured trust level. Naming an account grants nothing while the administrator is present.
- **Break-glass activation** requires the administrator to be unreachable for a configured period, attested by a second person at or above the configured trust level, and a sealed recovery credential held outside the database — in the deployment's secret store, never in a row this instance holds.
- **Caretaker mode** is what a successor gets: the site keeps running and moderation and quorum continue, but no feature flag can be enabled, no AI budget raised, no billing change made, no extension installed, and the configuration surface is read-only apart from restoring service. Every action taken in caretaker mode is logged and published in the modlog (§19.12).
- **A returning administrator reclaims control** by presenting their own credential, which ends caretaker mode. The record of what happened while they were away is the first thing shown to them.
- **Critical operational documentation** — how to restore from backup, how to rotate the storage key, how to reach the registrar and the payment processor, what the instance's legal obligations are — is sealed the same way and is part of the backup set (§24.9).
- **The administrator's taste profile has a defined end.** If the administrator is absent beyond the configured period, influence from the taste profile stops rather than continuing to steer discovery on an absent person's preferences; discovery falls back to the baseline engines (§16.1) and says so.
- **No break-glass path bypasses the audit trail.** The mechanism exists to keep the instance administrable, and its whole value is that its use is visible.

## 24.12 Proactive alerting

The dashboard (§24.1) shows current state to somebody who is looking at it. Alerts are for the hours when nobody is.

- Channels: email, webhook and a chat-bot endpoint, each configured separately with its own destination and severity floor.
- Severity: `informational | warning | critical`, with the floor applied per channel, so a channel subscribed to critical only does not receive the informational stream.
- Conditions alerted at minimum: storage pressure above a configured fraction; job queue depth, failure rate and stalled leases; AI provider error rate and budget thresholds (§22.11); payment webhook failures; source credential mass expiry and per-source incident onset (§11.8); backup age beyond the configured interval; positivity queue depth and moderation backlog; migration or schema mismatch; certificate expiry; and a source's robots policy changing to disallow what an adapter needs.
- **Deduplication and hysteresis:** one alert per condition per window, and an alert clears only after the condition has been below threshold for a sustained period, so a metric oscillating at a boundary does not produce a stream of messages and closures.
- **Every alert names what to do**, not only what happened, and links to the relevant administrator page.
- **A status surface** may be enabled, public or internal, showing a coarse health state with no internal detail: whether the instance is operating normally, degraded or down, and never a count, an address or error text.
- **A channel's own failure is itself an alerted condition**, because a silently broken alert path is worse than no alert path.

## 24.13 Account dormancy and data lifecycle

Accounts outlive attention. The policy is stated, notified, and reversible for as long as it can be.

- **Dormancy is a notification first.** An account with no sign-in for a configured period receives notice that it is becoming dormant, what that changes, and how to prevent it. Nothing is actioned before the notice and its grace period have both passed.
- **A dormant account keeps everything.** No work, chapter, comment, rating, review, series, collection or message is deleted or hidden by dormancy. The account stays readable and its works stay published.
- **What changes is quota:** storage for new imports, active watches, queued jobs and AI spend caps fall to the dormant floor, while everything already held is retained. Existing imports are not evicted to make room for the rule.
- **Source credentials expire normally and are not renewed.** An expired credential is cleared as the credential policy already requires (§11.6), so a dormant account's stored secret is removed rather than left indefinitely.
- **Drafts are preserved and are not counted against active quotas.** A returning author finds their drafts as they left them.
- **Deletion is never automatic.** An account reaching an extreme dormancy threshold is not deleted; it is reported to the administrator as eligible for review, and any deletion then follows §24.8 including its notices.
- **A return restores the previous quota tier** without a support request, and the notices stop.
- The policy states its relationship to the instance's retention and privacy obligations (§24.7, §24.8) explicitly, including whether dormant data is included in exports and backups, rather than leaving the question to be inferred.

## 24.14 AI crawlers and scraping posture

The instance serves pages to people and to search engines that send readers.
It does not serve free bulk text to anyone else by default.

- **`robots.txt` is generated, not static.** Public eligible content is
  declared to well-behaved crawlers, AI-training crawlers are disallowed by
  default, and the disallow list is operator configuration with the default
  stated in the operator docs. A crawler that ignores `robots.txt` is not a
  policy problem but an abuse one, and §24.5's layered defenses apply to it
  like any other automated traffic.
- **No bulk text endpoints.** There is no export, feed, API scope or sitemap
  variant that returns complete bodies at volume to an anonymous or
  broadly-scoped caller. Download quotas (§13), API rate limits (§23.1) and
  the feed-token rules (§23.5) are the boundary, and they are already
  per-identity and bounded.
- **Authors state their wishes; the instance states its capabilities.** A work
  carries an author-set `ai_training` assertion — allow, deny, unset — shown
  as metadata and exported with the work. The instance enforces what an
  instance can enforce (no bulk endpoints, robots defaults, API terms); it
  does not pretend an assertion binds a scraper that never asked. The
  assertion's honest description is "this author's stated preference,
  recorded", never "protected".
- **Instance terms say it once.** Scraping for AI training is not an accepted
  use of the public API or the public pages, and access granted to a client
  that does it is revoked. That is a terms-and-abuse statement enforced
  through §24.4–24.5, not a technical guarantee, and both halves are stated.

---

# 25. Milestone 20: Hardening and Release

## 25.1 Functional browser journeys

Automate:

1. Register → create pseud → publish → read.
2. Apply for invite-only registration → moderator approval → register.
3. Import → update → bookmark → export.
4. Add source credential → import → expire → renew.
5. Bibliography preview → partial batch → restart → resume.
6. Add author watch → new work appears → import.
7. Preservation dry run → review → approved publication.
8. Cross-post a work → verify destination.
9. Download → disconnect → read offline.
10. Rate privately → publish review → verify visibility.
11. Record history → set reading goal → view progress → pause → clear.
12. Search bound character attribute → exclude ship → filter by mood.
13. Search with typo → accept suggestion → results returned.
14. Search private body phrase → verify no cross-user leakage.
15. Save query → pin view → migrate query version.
16. Change engine → install recipe → opt out.
17. Post positive comment → verify delivery.
18. Post negative comment → verify held → moderator review → decision.
19. Author opts in to critique → constructive comment → delivered.
20. Forum read state → mention → digest → reconnect.
21. Report → quorum → appeal.
22. DMCA notice → content restricted → counter-notice → quorum reversal.
23. Earn credits → reserve → capture/refund.
24. Request AI translation → cost quote → review → publish.
25. Install extension → deny permission → fork → uninstall.
26. Install paid extension → verify entitlement.
27. Configure webhook → trigger event → verify delivery.
28. Link bot → import privately → revoke.
29. Subscribe → verify quota changes → cancel.
30. Wishlist item → vote → claim → fulfill.
31. Natural-language search → parsed AST shown → edit → execute.
32. Export account → delete account.
33. Backup → restore to a clean instance.
34. Complete critical journeys in both initial locales.
35. Log in → earn daily credit → read chapters → earn action credits → finish work → earn completion credit → verify author earned credits.
36. View leaderboard → verify own rank → opt out of public display → verify hidden.
37. Earn badge → verify "Awarded ×N" display → verify global count in catalog.
38. Maintain reading streak → miss day → verify neutral reset message → use streak freeze → verify streak preserved.
39. Publish work in admin-taste category → verify author credits include silent demand multiplier → verify no taste-related label appears anywhere.
40. Suggest a feature → verify the raw text is stored → verify it joins an existing card or opens one → enter the arena → name best and worst → verify every implied rating moved.
41. Curator moves a card from Ideas to Up Next → verify the arena stops drawing it → verify the move is in the log with the actor and reason → verify the rating is unchanged.
42. Publish a changelog entry for a shipped card → verify the card links to the entry → verify the entry links to the card.
43. Import a fan film from a supported video platform → verify attribution, description, duration and tags → curate the tags → publish → verify it appears in search and on the fandom page.
44. Set an instance to reference-only → attempt a media upload → verify the refusal names the policy → import the same media by reference → verify no bytes were stored.
45. Open a media work with no transcript → verify the page says so → attach a machine transcript → verify it is labeled → replace it with the author's own → verify the machine revision is retained.
46. Share a public work → verify the card renders → request the card URL unauthenticated → verify it is indistinguishable between an unlisted work and a non-existent one.
47. Post a link to this instance's own work in the forum → verify the preview appears with no outbound request → post a link to an unknown host → verify it renders as a plain link.
48. Make a work private → verify a previously cached preview stops being served.
49. Register a new account → pick fandoms, moods, formats and content notes → verify the first session ends with a work opened and the reason stated.
50. Author enables tips on a work → reader tips in credits and in money → verify the credit ledger and the earnings ledger record them separately → verify no ranking change for the priced work.
51. Author sets early access on a chapter → paying reader reads it before `public_at` → non-paying reader sees the honest paywall state → after `public_at` everyone reads it → verify the paying reader's access persists after the work becomes free.
52. Reader subscribes to a work → author publishes a chapter → verify one notification → verify the author cannot see the subscriber list.
53. Save a search → enable its alert → a matching work is published → verify the notification names the view and respects the reader's permissions.
54. Change the accent colour → verify it applies to both layout presets → export the appearance bundle → import it on a second account → verify reader settings and dashboard layout carried across → set custom reader CSS on one work → verify it is scoped to the reading surface and absent elsewhere.
55. Author earns above the graduated cap bands → verify the overflow lands in Pool B → verify /api/v1/meta shows the median, cap value, and overflow.
56. Author declares a work `generated` → verify tips still credit Pool A → verify Pool B distributions exclude the work → verify the work page shows the declaration.
57. Author declares a work `co-written` → verify the Pool B numerator applies the 0.3× multiplier.
58. Subscriber reads author A for 30 minutes and author B for 10 → verify Pool A attribution splits 75/25 → verify the earnings ledger shows the reading-time weights.
59. Operator changes the cap multiplier → verify /api/v1/meta shows the pending change and its effective date 90 days out → verify the old multiplier still applies until then.
60. New account (15 days old, TL0) meets no other exclusion → verify Pool B excludes it → verify the account sees the reason.
61. Browse `/fandoms/HP` → `for-you` first → switch to `new` → paginate to the last page → the last
    page contains a work `for-you` ranked 500th → verify the reachable set and both counts are
    identical under the two sorts.
62. Anonymous visitor on an instance with undeclared topics → verify the browse default is neutral
    and no reason field names a theme term.
63. Operator declares one public topic → verify `/api/v1/meta` names it, the mechanism becomes
    documented, and a reader may see a coarse bucket for their own weight; declare it private
    instead → verify the bucket disappears and reasons degrade to one undifferentiated line.
64. Operator configures a cohort taste source of 3 accounts → verify startup refuses with a named
    reason; configure 5 → verify the source is accepted, and after one member withdraws the profile
    recomputes and no other reader's dial value changes.
65. Two readers (one aligned, one not) upvote the same wishlist item → verify the demand score moves
    differently for each → verify neither reader can see any weight, component or attribution.
66. Twenty aligned accounts upvote one bounty while two hundred readers upvote another → verify the
    unweighted majority is not reversed, and the disagreement routes to §19.4 quorum review.
67. Operator funds a large bounty with purchased credits → verify the bounty's fulfillment priority
    rises and its funder's demand weight does not move at all.
68. Operator sets `demand_diversity_percent` to 20 → verify at least 20% of surfaced demand carried
    no boost; set it to 0, or set `taste_floor × taste_ceiling > 1.0` → verify startup refuses both.
69. Two readers with identical contribution records in disjoint fandoms vote on the same item in
    fandom A → verify their weights differ there and match on an item in neither fandom.
70. One author publishes twelve mediocre works, another publishes one excellent work → verify the
    §9.7.4 quality signals separate them and the excellent work wins `top`, and no surface ranks the
    twelve by count.
71. Operator attempts a leaderboard category whose metric is words written or hours online, or an
    all-time placement → verify neither can be configured (§9.7.5, §28.10).
72. Reader contributes heavily, then stops for six months → verify their demand weight decays below
    a currently-contributing reader's, and that nothing anywhere accrued a lifetime tally.
73. Reader wins first place in a weekly leaderboard category → verify the reward is paid once, the
    next period starts empty, and no level, XP or all-time board exists to display the win.
74. Every §43.1 surface is probed with an unknown `sort` value, then with `for-you` while signed out
    on a private-topic instance → verify a named error in the first case and a neutral order in the
    second.

## 25.2 Security tests

Cover stored XSS, CSRF, SSRF and DNS rebinding, credential forwarding across redirects, file traversal, malicious archives and decompression bombs, object-level authorization, pseud isolation, search snippet and count leakage, shared-cache existence leakage, session/token revocation, credit races, webhook replay, plugin exhaustion, CSS resource exfiltration, private cache leakage, bot channel-context errors, email relay abuse, feed-token logging, retention and deletion failures, positivity filter bypass attempts, translation permission bypass, extension purchase entitlement bypass, shadowban visibility leaks, DMCA workflow abuse. Cover link-unfurl SSRF and outbound-request absence, media embed provider allow-list bypass, media reference leaking a private work, share-card and preview existence leakage for ineligible works, transcript leakage of a restricted work.

## 25.3 Accessibility

Automate what can be automated, then manually test keyboard-only navigation, screen-reader reading and forms, dialogs, editor, reader settings, command palette, dashboard reordering alternatives, query-builder errors, zoom and mobile layouts, reduced motion, contrast, challenge fallback, both appearance presets, comment interface with author feedback preferences.

## 25.4 Performance

Seed: 10,000 works, 1,000 accounts, realistic chapters and metadata, large works, dense tags, private imports, body-search documents, forum and bookmark activity, batch-import history, translation records, held comments, extension installations.

Benchmark idle memory, read latency, metadata and body search, fuzzy suggestion latency, progress writes, concurrent browsing, one heavy conversion, one AI translation, import backlog, bibliography enumeration, search indexing, extension execution, real-time catch-up, positivity classification throughput, disk growth and cache eviction.

Define "100 concurrent users" through a reproducible request mix and think time.

Record actual results. If a 1 GB profile fails, reduce budgets or mark the workload unsupported.

## 25.5 Platform and integration evidence

Address x86-64, ARM64, SQLite, PostgreSQL, supported browsers, PWA limitations by browser, converter versions, SMTP delivery, each website adapter, each bot adapter, each AI provider, federation peers used in tests.

Fixture success is not live verification.

## 25.6 Cognitive accessibility

Keyboard, screen-reader and contrast requirements are verified already (§25.3). Cognitive accessibility is a separate obligation and is tested separately, because a page can pass every automated check and still be unusable to a reader who has lost their place.

- **Predictable navigation.** Primary navigation, the position of a work page's actions, and the shape of a list are consistent across routes. A layout that moves between pages is a defect.
- **Controls do what their label says**, and a destructive control is never adjacent to a benign one without a confirmation or an undo.
- **Progressive disclosure on complex surfaces.** Advanced search filters, dashboard composition, the recipe builder and the taxonomy editor show their essential controls first and reveal the rest deliberately, and nothing a reader needs to finish the task is hidden.
- **Plain language in errors and help.** An error states what happened, what it means and what to do; it never leads with a code, and a code is something a reader can quote in a report rather than the message itself. Technical detail moves behind a disclosure instead of being removed.
- **Sensory controls beyond reduced motion:** a reduced-animation setting that removes transitions rather than shortening them, a lower-contrast-but-still-compliant preset, and a simplified page preset that drops decorative imagery and secondary panels.
- **Time and attention:** no countdown that expires a reader's work, no session timeout that discards an unsaved draft (§8.3 already preserves local text, and this states the expectation at the interface level), and no infinite scroll on a surface where a reader must be able to reach a footer.
- **Reading-position orientation** on long pages: which work, which chapter or unit, and how much remains, stated in text.
- Cognitive accessibility is part of the milestone's manual pass (§25.3's list) rather than a separate deferred item.

---

# 26. Route and API Ownership

| Surface | Frontend routes | API owner |
|---|---|---|
| Discovery | `/`, `/discover`, `/blind-date`, `/dashboard`, `/surprise` | discovery |
| Onboarding | `/welcome` | identity/discovery |
| Fandom pages | `/fandoms/:id` | discovery |
| Recipes | `/recipes/*` | discovery/extensions |
| Search | `/search`, `/search/advanced`, `/find-fic` | search |
| People | `/people`, `/u/:handle` | identity/content |
| Reader | `/works/*`, `/series/*` | content/library |
| Media works | `/watch/*`, `/listen/*`, `/media/*` | content/imports |
| Writing | `/write/*` | content |
| Imports/library | `/library/*` | imports/library |
| Watches | `/library/watches` | imports/library |
| Source status | `/sources`, `/sources/:id` | imports |
| Cross-posting | `/write/:id/cross-post` | imports |
| Community | `/forum/*`, `/groups/*`, `/messages/*` | community |
| Sharing | `/works/:id/card`, `/api/v1/unfurl` | content |
| Events | `/challenges/*`, `/requests/*`, `/wishlists/*` | community |
| Translation | `/translations/*` | translation |
| Governance | `/trust/*`, `/moderation/*`, `/curation/*`, `/appeals/*` | governance |
| Roadmap | `/roadmap/*`, `/roadmap/board`, `/roadmap/changelog` | community |
| Credits/billing | `/credits/*`, `/billing`, `/subscribe` | economy |
| Marketplace | `/marketplace/*` | extensions |
| Webhooks | `/settings/webhooks` | extensions |
| Help | `/help/*` | app/documentation |
| Developer API | `/developers/*`, `/api/v1/*` | relevant module |
| Statistics | `/stats` | restricted aggregate service |
| Settings | `/settings/*` | relevant module |
| Administration | `/admin/*` | restricted administration |
| Bot clients | external clients, linking under `/settings/integrations` | integrations |

Generate an endpoint inventory from implemented routes and compare with requirements in CI.

For every endpoint document authentication, acting pseud, authorization, request schema, response schema, error codes, rate limits, idempotency, privacy classification, cache policy, retention implications, public API stability status, positivity filter application, credit cost.

---

# 27. Tutorial Delivery Plan

Each chapter contains:

1. Starting checkpoint.
2. What will work by the end.
3. Concepts introduced.
4. Commands.
5. Exact file changes.
6. Important code explanations.
7. Tests.
8. Expected UI behavior.
9. Troubleshooting.
10. Commit/checkpoint.
11. Verification status.
12. Privacy and operational consequences.

Suggested checkpoints:

```text
v0.01-running-app
v0.02-design-system-i18n-help-slots
v0.03-identity-registration
v0.04-publishing-feedback-preferences
v0.05-reader-reactions-history-goals
v0.06-jobs-storage-secrets
v0.07-importing-watches-preservation-crosspost
v0.08-positivity-filter
v0.09-exports-offline
v0.10-library-saved-views
v0.11-search-taxonomy-mood-fuzzy
v0.12-discovery-recipes-dashboard
v0.13-community-presence
v0.14-events-wishlists
v0.15-governance-dmca
v0.16-economy
v0.17-marketplace-webhooks
v0.18-translation
v0.19-integrations-ai-search
v0.20-operations
v1.0-release
```

The tutorial, contextual help, API documentation, and operator documentation describe the same implemented behavior.

---
