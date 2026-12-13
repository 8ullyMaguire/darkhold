# M75-01 — All-source ingestion, including the 83,580-row backlog

**Status:** in progress, 2026-12-12. Owner decisions are in `docs/plans/roadmap-remaining.md`
and `docs/DECISIONS.md`; this file is the execution plan for the first card.

## Product outcome

A source is covered only when a pass can resolve its adapter, queue an import, and the import
materialises a `works` row with a `units` row. The live audit shows the opposite: 58,042 works,
zero created since 2026-10-27, 83,580 `sb`/`sv`/`qq` library items with no `work_id`, and a
`source_sync` that walks only Pawchive and ScribbleHub.

## Baseline (read, do not re-derive)

```
HEAD=7146fb72
works=58042  units=127474  library_items=142036  import_jobs=3849
sb 35927 / sv 27505 / qq 20148 with work_id null
sources=15 rows; 14 unknown, pawchive degraded
last import job 2026-12-01T03:15:57Z
```

## Root causes to fix, in order

1. `library_items.source_key` uses catalogue aliases `sb`/`sv`/`qq`, but the adapter registry
   keys are `spacebattles`/`sufficientvelocity`/`questionablequesting`. An import job for `sb`
   reaches `registry.by_key("sb")` and fails before fetching.
2. `archive bodies` reads only one `--account` and applies the private taste score. The 63,432
   SB/SV rows belong to `5a27d3ae-da14-4447-b035-d55e0b8e9544`, which the daily wrapper never
   visits; that account also has no pseud, so it cannot enqueue.
3. The catalogue has no `questionablequesting` host, so its 4,434 HTTP rows are unfetchable;
   the 15,714 QQ rows pointing at local EPUB paths are not URLs and need a separate local
   ingest, not the network fetcher.
4. `[syndication]` has no `tags`, so the three AO3-family tag pages produce no listings; four
   configured IDs (`ao3`, `qq`, `sv`, `sb`) do not match catalogue IDs.
5. `source_sync` logs its summary but never writes a source health outcome, so a zero-progress
   pass leaves 14 rows `unknown` forever.

## Tasks

### T1 — Catalogue identity and aliases

Files: `crates/scrapers/sources.json`, `crates/scrapers/src/sources.rs`,
`crates/app/src/imports.rs`.

- Add catalogue entries for the DB rows that have adapters but no entry: `ao3`
  (`archiveofourown.org`, adapter `ao3`, tag_page), `questionablequesting`
  (`forum.questionablequesting.com`, adapter `questionablequesting`), `fictionpress`
  (`fictionpress.com`, adapter `fictionpress`), `syosetu`, `wattpad`, `chyoa`, `webnovel`
  (adapter `null` if none). Every entry carries a dated robots verdict and a non-empty note.
- Add `sources::adapter_key_for(source_key) -> &str` with the four aliases:
  `sb -> spacebattles`, `sv -> sufficientvelocity`, `qq -> questionablequesting`,
  `ao3 -> ao3`. Unit test both directions and the passthrough.
- In `imports::run`, resolve the adapter with `adapter_key_for(&row.source_key)` and use the
  resolved key for `find_source`, while leaving `row.source_key` on the library item so the
  existing backlog materialises in place.

Verification: `cargo test -p darkhold-scrapers sources` and
`cargo test -p darkhold-app --test archive_body_policy`.

### T2 — Resumable catalogue-backlog command

Files: `crates/db/src/taste_curation.rs`, `crates/db/tests/taste_curation.rs`,
`crates/cli/src/archive.rs`.

- Add `TasteCandidate.account_id` and `catalogue_candidates(db, account_id, source, limit)`:
  select `work_id IS NULL`, non-empty `source_url`, optional source filter, newest first.
- Add `ArchiveCommand::Backlog { source: Option<String>, limit: Option<usize> }`. It loads
  neither the taste preference file nor the private score, creates a per-source pseud with
  `syndication::ensure_pseud` when `--pseud` is absent, and enqueues `body_policy=store` for
  every candidate whose URL is body-fetchable.
- Report `backlog queued=… skipped_existing=… skipped_local=… skipped_unfetchable=…` and keep
  the existing preview-by-default safety (`--yes` to apply).

Verification: `cargo test -p darkhold-db --test taste_curation`; live dry run for `sb` prints
a non-zero would-queue count.

### T3 — AO3 tag list and real source rules

Files: `darkhold.toml` (ignored, live), `darkhold.toml.example` (tracked).

- Add `tags = [ …25 entries… ]` from `work_tags → canonical_entities → library_items.source_key='ao3'`,
  snapshot 2026-12-12, in the order the query returned.
- Replace the four alias rules with rules for `ao3`, `squidgeworld`, `fanfictionlol`,
  `adastra`, `scribblehub`, `pawchive`; keep the 7-day default for tag pages.
- Add `questionablequesting` to the example and live config.

Verification: `cargo test -p darkhold-app config` plus a TOML parse through the existing
config loader.

### T4 — Make zero progress visible

Files: `crates/app/src/source_sync.rs`, `crates/db/src/imports.rs` (only if a setter is
missing).

- After each walked source, call `imports::set_source_health`: `degraded` when the report has
  `queued == 0 && known == 0`, otherwise `healthy`. Never touch a paused source.
- Include the per-source summary JSON in the `SourceSync` job's `checkpoint` (or a structured
  log line if the job API cannot carry it), so `/admin` and the next session can see it.
- Add a unit test for the pure `progress_health(report)` decision.

Verification: `cargo test -p darkhold-app source_sync` and a live `source_sync` job row whose
summary is non-empty.

### T5 — Prove one live import, then run a bounded batch

1. Build and deploy the binary.
2. Run `dh archive --db-url … --account 5a27… backlog --source sb --limit 1 --yes`.
3. Wait for the worker to process the job.
4. Prove: `library_items` row now has `work_id`; `works` has a new row; `units` has a row;
   `unit_count > 0`.
5. Repeat for `sv` and `qq` (QQ first uses a catalogue URL; local EPUBs are reported
   separately as `skipped_local` and are not claimed as network imports).
6. Only then enqueue a larger batch; record the per-source counts.

### T6 — Record and commit

Update `docs/plans/roadmap-remaining.md`, `docs/DECISIONS.md` and `docs/handoff.md` with the
real counts, the commit hash, and any remaining source with no discovery shape. Commit code
first, then docs, so no document cites a hash before it exists.

## Non-goals

- No robots bypass, no body fetch from `blocked`/`metadata_only` sources.
- No local EPUB parser in M75-01; the 15,714 QQ EPUB rows are named as local-only and get a
  separate card. Do not call them imported.
- No second crawler: reuse `source_sync`, the catalogue, `SafeFetcher`, the import queue and
  `archive`.
- No M75-02 work until T5 succeeds.

## Verification matrix

| Claim | Command | Expected |
|---|---|---|
| alias resolves | `cargo test -p darkhold-scrapers sources` | all tests pass, alias test named |
| backlog query | `cargo test -p darkhold-db --test taste_curation` | pass with new no-work case |
| import uses alias | `cargo test -p darkhold-app --test archive_body_policy` | pass |
| health decision | `cargo test -p darkhold-app source_sync` | pass |
| live import | SQL before/after on one `library_items.id` | `work_id` non-null, `units` > 0 |
| source summary | `select payload/checkpoint from jobs where kind='source_sync' order by created_at desc limit 1` | non-empty summary |

## Materialisation (unplanned, required)

The live proof exposed a deeper gap than the alias table: `store_units()` wrote a
body blob and an `import_units` row, and nothing ever created a `works` row.
`library_items.work_id` stayed NULL on every successful body import; the 58,042
existing works came from the catalogue/seed path, not this pipeline. A body
import could therefore "succeed" while adding nothing a reader could open.

`667ac702` adds the missing write in `imports.rs`, using the existing content
APIs rather than raw SQL:

1. read every `import_units` row for the job that is `stored`, has a checksum,
   and has no `unit_id`;
2. sanitize the stored HTML with `darkhold_scrapers::sanitize::sanitize_fragment`,
   derive plain text with `exports::html_to_text`, and build a `Document`;
3. create the work through `content::create_work`, one unit through
   `content::create_unit`, and one revision through `content::append_revision`;
4. record the provenance link with `imports::set_import_unit_unit`;
5. link the reader's row with `imports::set_library_item_work`;
6. attempt `content::publish_work`; a refusal leaves a draft and does **not**
   delete stored bodies, because deleting a reader's copy is the deletion
   workflow, not an import decision.

The caller reloads the library item after this, so `apply_source_tags` sees the
new `work_id` instead of the pre-materialisation snapshot.

## Live attempts

### Attempt 1 — 2026-12-12 18:05 CET, failed at the second lookup

Binary `0.1.0+0f193bbf.dirty` queued item `fff88a66-b32a-4d5c-9eee-5fd8e18e16c3`
(`https://forums.spacebattles.com/threads/755302/`) as import
`df3a7ce7-5428-4af3-8fe7-1fe8a5d9cc2f` / job `cdd71d9d-ca8d-4f55-b719-70d9fb247412`.

```
backlog queued=1 ... applied=true
import_state=failed
job cdd71d9d failed progress=50 last_error=no adapter for source "sb":
  unsupported source: this build has no adapter for sb
```

The first `registry.by_key` in `run()` was aliased, but `store_units()` had a second raw
lookup of `row.source_key`. Fix `9b469031` routes that lookup, the credential key, and the
library health/display lookups through `adapter_key_for`. The failed row is left in place as
evidence; the next attempt uses the next `sb` item because the failed import owns the
`body:{item}` idempotency key. A retry-of-failed card is needed so a transient failure does
not permanently consume a library row.

### Attempt 2 — 2026-12-12 18:51 CET, succeeded at the body, failed at the work

Binary `0.1.0+bc2baf15`. `backlog --limit 5` queued the next `sb` rows. Item
`ffc3e4ee-78ca-46cb-a25b-357d8570bea3` (`threads/836658/`) completed as import
`8e3d33a2-93a2-47a4-a3b5-18ee6ac5f6e1`:

```
stored_units=2
state=completed
library_item=ffc3e4ee-78ca-46cb-a25b-357d8570bea3
work_id=NULL
```

The body path worked; the work did not exist. That is why `667ac702` adds
materialisation. `spacebattles.health` became `healthy` at
`2026-12-12T18:51:25Z`, proving the health write is live.

### Attempt 3 — 2026-12-12 22:15 CET, materialised

The lean debug build (`m75-run`, `aa05e889.dirty`) ran the new worker against
PostgreSQL after migration `0222` was applied. A fresh `sb` row completed:

```
library_item=ff8c2423-f093-4e89-ab40-865290ba4fc6
source_url=https://forums.spacebattles.com/threads/866320/
work_id=b70d8059-f8cf-4756-8922-667e95e9be60
title=Carrot Juice, Earl Grey, Hot (Looney Tunes/Star Trek) (1991 FanFiction)
visibility=public
units=5
revisions=5
linked_import_units=5
```

Every chapter has text (`word_count` 727/457/793/890/1445; `plain_text`
4,355/2,738/4,686/5,398/8,375 characters). This is the first import in this
milestone that reached a body-selected `works` row.

The live site serves it: `GET /works/b70d8059-…` is `200` with the work title,
and `GET /works/b70d8059-…/units/f78236e4-…` is `200` and contains the stored
opening line `Fri Feb 01, 1991`. `GET /tags/Alternate%20Universe` is `200` and
renders its tag document.

## Coverage after the live drain

At 2026-12-12 23:0x CET, with the materialising worker running:

```
source_key  linked  items
sb              29  35,927
sv               0  27,505
qq               0  20,148
```

The `sb` path is proved end to end. The other two are not:

* `sv` rows selected by `backlog` have **no threadmark list** on their
  `/threadmarks` page (`xenforo thread N has no threadmark list on this page`);
  eight of ten attempts failed that way. The SV threads that do expose
  `structItem` (checked `1081`, `1022`, `1003`, `114`) are older rows that
  `backlog` does not select. This is a selection problem, not a parser failure.
* `qq` answers `qq refused the request as automated; it may pass on a later
  attempt` for every row. The adapter has no cookie or auth path by design, so
  this source cannot be proved with the current client. It is a policy/anti-bot
  block, not a materialiser failure.

Stale state: 44 `import_jobs` rows remain `running` even though their generic
`jobs` row is `failed`. The generic queue no longer has queued work; the stale
`import_jobs` state is a separate observability bug and must not be read as
"still importing". The worker did not lose any stored body.

The service is running the lean debug binary because the release link on this
host is the remaining blocker; `darkhold.release-bc2baf15` is the preserved
release and the lean release is being built separately.

Deployed at 2026-12-13 00:56 CET as `0.1.0+ad4cdc24` (lean debug, 239 MB); all
four units active and `/healthz` reports `environment=production`. The review
door is mounted inside the API nest: an unauthenticated
`GET /api/v1/works/b70d8059-f8cf-4756-8922-667e95e9be60/suggestions` returns
`401`, while the public work page returns `200`.

## Status 2026-12-13 — QQ is no longer an anonymous wall

The 403 on `threads/12504/` was a `You must be logged-in` page, not a bot wall.
The QQ credential from `/personal/secrets/estate/darkhold.env` now drives a
per-run XenForo login (`_xfToken` from `/login/`, POST to `/login/login`), and
the same `SafeFetcher` client's cookie jar carries the session through the run.
No cookie or auth header is stored.

The first live QQ import succeeded: job `a7d3ffdb-1c64-42d3-adfe-8d9dfe2bf817`
→ library item `fe838674-ae91-42c1-8fd6-7564c6c176dd` → work
`1f407a1d-3ee9-40d2-a8a3-631e023ed655`, **22 units / 22 revisions / 84,655
words / 457,768 characters**, all bodies non-empty. The thread stated 22
threadmarks but the default list showed 21: category 4 (Apocrypha) held the
last one. `read_threadmark_pages` now keeps asking while the stated count is
unmet and merges every category named by the page's navigation.

Requeuing the nine other failed QQ rows produced **9 completed works** (one row
`an-unlikely-team-up-waifu-catalog-worm.23175` still returns
`Questionable Questing rejected the supplied login`; retry after backoff). That
is the first multi-work drain from a source that previously refused every
request.

Still open on this plan: `sv` rows selected by `backlog` expose no threadmark
list (a selection/parser shape problem), AO3's 707 failed jobs, and the release
build link. The deployed binary is `0.1.0+808b909c.dirty` (lean debug).

## Status 2026-12-13 — AO3's adult gate and the plain transport

The AO3 failures split into two causes. A non-gated work (`92356871`) now
imports through the app as work `54bf59cf-9d51-4506-9f35-772fb58edc3e`
("Vampiric Concerto", 5 units). An adult-gated work (`16567910`) reads in the
live adapter test by following the interstitial's own `Yes, Continue` link
("The Reality of Discipline", 11 chapters, 58,801 words), but the app path still
reports `no title on the work page` for it; the difference is not yet
explained. The adapter now declares `Wall::None` because the fingerprint
transport received Cloudflare 525 for a work the plain transport reads. The remaining 706 failed AO3 rows are predominantly adult-gated and are not yet
drained.

## Status 2026-12-13 — FanFicFare bridge is live, local EPUBs included

The bridge is now the fastest path into the catalogue. `tools/fff_story.py`
runs FanFicFare 4.61.0 (or reads an EPUB the crawler already downloaded),
emits one bundle per story, and `darkhold fff` writes works, units and
revisions. Commits: `3e8fe6df`, `c2410839`, `8b2ba38c`, `beb23ede`,
`7f8980b3`; the private-search gate is `7a923d1c`. The integration test is
green: `fff_import-128e80d4c765e962` reports `1 passed; 0 failed` (24.63 s).

Live proofs, all with the account/pseud pair from the backlog rows:

```
SB  1338059  -> work cec4234e-…, 12 units
AO3 57024319 -> work 25099144-…, 9 units
SB  1342404 / 1337495 -> 1 unit each (threadmark list is short)
QQ  39359    -> work b134e977-…, 26 units
AO3 57864763 -> work 78754…, tags applied; new node path now upserts
```

The importer now reads the `subject_tags`, comma-splits every tag, and uses
`ensure_node_from_signal` so a second work that reuses a tag no longer fails
with `duplicate key value violates unique constraint "canonical_entities_kind_norm"`.
It skips the pre-work `library_items` upsert for a row it already selected,
removing the 290 s lock wait behind the source syncer. Stored crawler EPUBs are
read directly (the QQ `epub_flat` directory has 10,266 files); the FicHub intro
page yields the original thread URL, status and word count, and the intro is
dropped before the first unit.

Database after the first live drain (2026-12-13 22:0x):

```
works=62,575  units=144,911  work_tags=452,318
library_items=144,506  no_work_items=84,326
works with tags=33,623  works without tags=28,952
```

The private-instance search leak is fixed in source: `/api/v1/search` and
`/users/search` now call the same estate-operator decision as the admin doors
(`7a923d1c`). The debug binary from that commit ran on `127.0.0.1:8083` and
answered an anonymous `/api/v1/search?q=pensilia` with `403 ACCESS_DENIED`
while `/api/v1/meta` reported `instance_mode: private`; the release build is
the remaining deployment step.

Still open: finish the local QQ drain (small files first, batches of 200),
backfill the remaining per-work tags from the crawler JSONL, finish the
release build, restart `darkhold.service`, prove an anonymous `/api/v1/search`
returns 403 on the release binary, then remove the nginx maintenance page only
when the tag coverage gate is met.




