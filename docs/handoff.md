> **First read is [`docs/STATE.md`](STATE.md).** This file is the chronological handoff — what changed and when; it no longer opens the document set.

## Current state — where to resume

The open queue, gates and blocked table are in `docs/plans/roadmap-remaining.md` under `Current state — open work`; that section is authoritative. The standing `/goal` paragraph is `docs/plans/next-goal.md`. Do not re-derive “what is left” from this history file.

**Feature ledger (2026-11-23):** this file is history, not a list of what exists. Current feature counts are in
`docs/FEATURE-LEDGER.md`, generated from `docs/requirements.csv`; row-by-row status and evidence stay in that CSV.
Do not add another “current state” list here.

**Faceted-search brief (2026-11-26):** an outside brief was triaged against that CSV, not accepted at face value.
Seven rows are queued as FS-01/02/03 and FS-04..FS-07 in `docs/plans/roadmap-remaining.md`, ranked by live supply
and use; the rest is already implemented or explicitly parked. See
`docs/spec-amendments/faceted-search-brief-2026-11-26.md`.

## 2026-11-26 — FS-07 reading-time facet (fc0940b7)

The facet scan now answers a `reading_time` group from the same word-count rows as `length`, using a stated 200 words/minute and five measured bands (`under_30m`, `30m_90m`, `90m_2h`, `2h_5h`, `over_5h`) plus the existing `unknown` count. The `90m_2h` band closes a gap the brief's four labels would otherwise leave. Clicking a band emits the equivalent `words:` range, so no new grammar was added. This was the last unblocked roadmap row; the only remaining roadmap row is blocked `FS-02`.

## 2026-11-26 — FS-06 zero-result rescue (ce4e366e)

A zero-hit query now returns up to three named clause removals, each verified server-side to return rows. When one clause is impossible, a second pass removes that blocker plus one more clause and names both. The SPA renders them in the empty state; clicking one rewrites `?q=` and reruns the search. Proof: domain 1/1, app acceptance 1/1, mutant exit 101, Search DOM 30/30, live API 3/3 non-empty, browser click removed the impossible tag.

## 2026-11-26 — FS-01 crossover facet (9ab9066c)

`crossover:exclude` and `crossover:only` compile to a correlated count of distinct fandom taxonomy nodes; no new column or migration. The SPA offers both as mutually exclusive presets, so one click replaces the other mode instead of producing a contradiction. Proof: parser 1/1, dual-engine SQLite 1/1 and PostgreSQL 1/1, mutant exit 101 at `only must keep exactly the crossover`, Search DOM 29/29, live `?q=crossover:only` 200, browser presets replace modes in the URL.

FS-02 is logged as blocked in the roadmap: its role tables are empty and no public source supplies roles; exact unblock and owner are recorded there.

## 2026-11-26 — FS-05 search within results (1c36bb46)

The SPA Search page now has a **Search within these results** field that appends a plain AND term to the active canonical query; it does not add a second filter model. Every run writes the full query to `?q=`, and the server-rendered `/search?q=...` restores it, so a copied link carries facets and scoped terms together. Proof: `Search.test.ts` 28/28, `svelte-check` 0 errors, release build 0, home 200, live browser probe all six assertions true.

## 2026-11-26 — FS-03 include/exclude chips (ead1bbba)

Search filter chips now flip between `field:"value"` and `-field:"value"` with one click; the chip is struck through while excluded and flips back. The Search filter bar is the single include/exclude surface; server-owned QueryStatePanel chips and entity-page `MetadataChip` selection controls were left alone. A direct load of `/search` serves the server-rendered page, so the live DOM proof navigates there from the SPA shell. Proof: `Search.test.ts` 27/27, `svelte-check` 0 errors, release build 0, home 200, live browser requests include -> exclude -> include with all six assertions true.

## 2026-11-26 — FS-04 saved-search discoverability (af11e192)

The saved-view and alert routes existed but the live tables were empty: 0 saved views, 0 alerts. The Search page now offers **Save this search** on any non-empty query and **Save and get new matches** in the zero-result state. It stores the canonical query as a `catalogue` view and attaches one daily alert in the same action. A library view was rejected because it would reinterpret a global search string against shelf/tag/status columns. Verification: `Search.test.ts` 26/26, `svelte-check` 0 errors, live POST saved-views 201, POST search-alerts 200 created, cleanup 204, proof rows 0.

## 2026-11-26 — UI critical pass (ee830b5c)

The full route sweep found three visual systems stitched together: server documents, SPA shell and injected Polaris
chrome. Fixed in place: Archive palette is genuinely dark and its link/footer accent now passes AA (probe
`count=0` after the `:root[data-palette=archive]` override); body state attributes make the injected bar auth-aware
without duplicate Search/Sign in (estate `48d1073`); landing metadata wraps as a row with a two-work-per-author cap
and `Browse all`; reader imported headings become quiet paragraphs and the external `/reader-position.js` adds a
progress rail and saved-position restore while the no-JS document stays readable; standalone controls reach 44px;
headings and empty states are actionable. The expanded 240-candidate landing pool caused a live 408 and was replaced
with a bounded scan. Verification: frontend 34/34, `svelte-check` 0 errors, landing 5/5, reader unit 1/1, release
build exit 0, 148-probe sweep 0 errors and `overflowX=0` everywhere. Row-by-row evidence is `UC-1`..`UC-10`.

## 2026-11-25 — shell UX repair (452b4087)

Signed-out Library card, 4-link + More nav (a screenshot caught six group menus still inline at 812/522px; collapsed to one More menu), styled header controls, dismissible PWA notice, mobile account door, compact footer, 16px body copy and 44px hit boxes. 24 targeted tests green, svelte-check 0 errors, Vite build green; live 1440/390 measurements clean. Rebuilt the embedded Rust binary because no assets.dir is configured in production.

## 2026-11-25 — final blocker retirement

TA3-2/3/B1/B2/B4 retired per owner decisions and live proof. Discord global registration verified with 1 command / 13 subcommands. Only TA3-B3 remains blocked.

## 2026-11-25 — unblock pass

Closed M64-06 (live data now has 4 tagged-and-engaged works) and M45-75-live (pawchive canonical hit; ao3 200/5). Fixed the NULL source-clock 500 found while probing ao3; rebuilt and deployed. Remaining blockers need owner actions; see `docs/OWNER-UNBLOCK-STEPS.md`.

## 2026-11-25 — M45-75 follow-up closed

Hit carries `source_key`/`source_updated_at`; CLI prints them. Sort proof now mutable and mutant-red. Migration 0220 adds the source/work index after EXPLAIN showed a scan; live plan uses it twice. Build 1m46, migrate 0, health 200, `0.1.0+af2441ca.dirty`.

## 2026-11-25 — M45-75 query vocabulary shipped

Dual-engine suite 1/1 on SQLite and PostgreSQL; domain and CLI targeted tests 1/1; app check exit 0. Release build 2m20 with the estate gate, deployed at `0.1.0+01c32f62.dirty`, health 200. Live anonymous `me:rated` -> 401 and `sort=nope` -> 422. Canonical public query returned 0 because source-linked works are not public published; parked with the exact unblock, no visibility change.

## 2026-11-25 — M45-77 live quorum closed

Owner-authorised generated credentials seeded three independent curator accounts; proposal `57faea22` passed 2/2 with two distinct voters, an active group exists and the public probe printed `PASS` (3 = 3). Credentials are 0600 in `/personal/secrets/estate/darkhold-curator-staff.env`. AO3 re-probe still 429. State table and ledger updated in the same commit.

TA3-4 is shipped: TheForce joined the XenForo family with a recorded public fixture, robots verdict, catalogue claim and a 10-second adapter pace. TA3-2's per-source import guard is in `10b610de` and deployed with `darkhold.service` plus `darkhold-import-worker@2..4.service` (4 active workers). Live probe: no source_key had more than one leased import; succeeded jobs rose 450→452 in 30 s; queued stayed 21,122 as AO3 429 retried. Live meta `0.1.0+d97e7f34`. This pass verified the final Pawchive BFS and hardened AO3 refetch: `--offset` (`2108da6f`) selects a bounded starting row and already-tagged works are skipped (`136c771b`). Live paced batches at offsets 0/20/100 applied with `works_tagged=0` because AO3 returned HTTP 429 on public probes; TA3-3 is parked with that exact unblock. The CLI was rebuilt and installed on thinkcentre; the server binary was untouched, so live meta remains `0.1.0+79f1de8c`.

## 2026-11-20 — TA2 complete

Deploy revealed four real defects, each fixed with a targeted red/green/mutant cycle: an `AuthorFrontier` source was skipped because it has no static listing; the `/recommended` suffix was mistaken for the author id; the catalogue's relative `recommended_template` was passed to `SafeFetcher` as if it were absolute; and full author URLs returned by the Pawchive parser were wrapped into the URL a second time. Pawchive BFS now walks from the single Dark Wolf Shiro seed and hands the adapter one clean author URL.

Live repair before body archiving: `dh catalogue --group-chapters --account … --yes` reported `scanned=27464 groups=464 merged=809 urls=464 applied=true`; Pawchive library rows fell from 27,464 to 26,655 and 464 keeper rows carry `source_urls` in provenance. A named 3.5 GB dump was taken first and verified with `pg_restore -l`.

The daily body wrapper ran successfully and wrote `~/.local/state/darkhold/archive-bodies.latest`. It uses `dh archive --db-url … --account … --pseud …` with the private 0600 preferences file copied to the deploy tree; discovery stays body-policy `skip`, selected works use `store`. The remaining 20k default in `bodies --limit` was removed: the flag is optional, unbounded by default.

Final deploy evidence: live meta `0.1.0+79f1de8c`; `dh` CLI rebuilt at `9608c16b`; daily wrapper ran with `body-select queued=11364 skipped_existing=9341 skipped_unfetchable=24232 cap=18446744073709551615 applied=true` and wrote its freshness artefact. The 7,924 invalid `archive` imports from the earlier run were deleted after the named dump; no `archive` import remains. A forced final `source_sync` job is queued behind a saturated single worker; the live pass before the last normalization fix already discovered 26 authors with no skipped source, and the new normalization is covered by a targeted test.

Acceptance commands and evidence: `cargo test -p darkhold-app --test syndication_frontier` 7/7; `cargo test -p darkhold-cli --test archive_cli` 3/3; `cargo test -p darkhold-db --test pawchive_grouping` SQLite+PostgreSQL green; `cargo test -p darkhold-scrapers --test efiction_fixtures` green. One mutant per fix reddened and was restored. Full estate gate was not rerun after the first 420 s timeout, per the targeted-test instruction.

## 2026-11-20 — TA2 code complete; final deploy in progress

All TA2 code rows are implemented on `master`: no 20k ceiling, Pawchive chapter grouping with a repair verb, private-taste body enqueue test, daily body wrapper/timer, live 24-hour syndication config with the one Dark Wolf Shiro seed and 120-day Pawchive window, and four new eFiction-family adapters with fixture-backed host claims. The other 20 catalogued sources have written coverage dispositions in `docs/SPEC-TA2-DAILY-AGGREGATION-AND-BODIES.md`. Targeted tests and one mutant per code row are green/red/restored. TA2-1 remains open until the release build and live restart finish.

## 2026-11-20 — TA2 roadmap opened; code work pending

New decisions: one Pawchive BFS seed at `https://pawchive.pw/patreon/user/13212571/recommended`, depth 3 only; Pawchive chapter submissions collapse into one library work; Pawchive admits only updates older than 120 days; AO3/QQ/SV/SB and other supported archives check daily without that window; bodies are archived for works with liked tags and no excluded tags; the 20k ceiling is removed; adapter coverage expands fixture-by-fixture. Spec: `docs/SPEC-TA2-DAILY-AGGREGATION-AND-BODIES.md`. Plan: `/home/alvaro/.hermes/plans/2026-11-20_214101-ta2-daily-aggregation-and-bodies.md`. Deploy happens once after TA2 code, not twice.

## 2026-11-20 — TA1 code shipped, live pilot pending

Shipped: pure taste scorer (`crates/taste/src/curation.rs`), provenance-tag preservation, per-job `body_policy` (`skip` for discovery, `store` for selected works), two-engine candidate query (`crates/db/src/taste_curation.rs`), and `dh archive rank|bodies`. Private preferences are a 0600 gitignored JSON expanded from the operator's AO3 searches, with low-weight runtime signals merged from the local reading list and bookmarks; those private files are never printed or committed. Targeted tests are green and one mutant per code task failed and was restored. Live 100-work pilot and full 20k run are still pending.

## 2026-11-20 — TA1 cross-archive taste archive started

Spec: `docs/SPEC-TA1-CROSS-ARCHIVE-TASTE-ARCHIVE.md`. Ledger row `TA1` added. Scope: metadata from all supported catalogued sources, private 0600 taste preferences, per-job body policy, 100-work pilot before a 20k cap, shortfall instead of padding. No reader-facing schema blobs and no source bypass.

## 2026-11-20 — M63-32 like-count half blocked

Pawchive's public API has no likes/endorsements field or endpoint. Its documented public surface has 14 operations; the five favorite operations are account-session `cookieAuth` endpoints. The public post page shows a Favorite button with no count. Views/comments are not a substitute. Clearing condition: an authenticated Pawchive favorites/likes export or an owner-provided session credential stored out of tree; no credential value belongs in chat or the repo.

## 2026-11-20 — M63-32 archive full pass complete

Background backfill finished: archive 28,488 scanned, 11,885 works tagged, 329,455 assertions, 57,724 nodes. Live coverage is archive 11,885 / 28,488 and pawchive 19,028 / 27,464. SQL over provenance proves those are exactly the rows carrying stored claims: archive 11,885 / 28,488 with non-empty `tags`; pawchive 18,890 / 27,464 with fandom/tags/characters (plus 138 rows tagged before this pass). The stored-metadata tag half is complete for archive and pawchive. AO3 still needs source re-fetch; 10 / 2,082 are tagged from the first applied batch.

## 2026-11-20 — M63-32 AO3 live batch

AO3 re-fetch dry run scanned 10 works and parsed 58 tag assertions without writing. Applied batch of 50: 10 works tagged, 303 assertions, 46 nodes created. AO3 coverage moved 0 -> 10 / 2,082 under the same named pre-write dump. Archive backfill was still running.

## 2026-11-20 — M63-32 AO3 re-fetch tool shipped

`dh catalogue --source ao3 --refetch --limit N` now fetches source metadata through Darkhold's own adapter registry and `SafeFetcher` with 1.2 s/2 s pacing, then writes the adapter tags as source assertions through the same idempotent helper. Dry-run by default. The earlier HTTP 429 cleared on a later probe.

## 2026-11-20 — M63-32 AO3 fetch probe

AO3's stored provenance has no tags, so its 2,082 works need a source re-fetch. A representative source URL answered HTTP 429 from this host, so that re-fetch is rate-limited right now and must be retried later with the site's own adapter and backoff. Archive backfill was still running; interim coverage was archive 2,922 / 28,488 and pawchive 19,028 / 27,464.

## 2026-11-20 — M63-32 live backfill started

Fresh named scoped dump taken before any write: `/personal/backups/darkhold-20261120-163011-m63-32-tag-backfill.dump` (1,006,466 bytes, `TABLE_DATA=2` for `canonical_entities` and `work_tags`, verified with `pg_restore -l`). Applied pawchive 500 (332 works, 624 assertions) and archive 500 (216 works, 6036 assertions), then launched full pawchive and archive passes. Pawchive full pass finished: 27,464 scanned, 18,890 works_tagged, 38,725 assertions, 3,102 nodes. Coverage moved pawchive 18,724 -> 19,028 and archive 0 -> 2,497 while archive was still running.

## 2026-11-20 — M63-32 live dry run

`dh catalogue --source archive --limit 50 --dry-run` on the live instance scanned 50 rows and parsed 865 source-backed assertions without writing (`applied=false`). The dry-run report now counts `works_tagged` as well. No live write has been made; the next step is a fresh named dump followed by bounded application.

## 2026-11-20 — M64-14 deployed live

`estate.py deploy darkhold --yes` completed: build exit 0 (1019 s), migrate exit 0, restart exit 0, five probes exit 0, `DEPLOY_EXIT=0`. Live `/api/v1/meta` reports `0.1.0+9c34e649`. No migration or data write was part of this deploy, so no new `pg_dump` was taken; the earlier named dump remains the rollback point.

## 2026-11-20 — M63-32 partial: provenance tag backfill tool shipped

`dh catalogue --db-url … --source KEY --limit N --yes` now backfills source-backed tags from `library_items.provenance_json` without re-fetching source pages. Dry run writes nothing; a real pass writes visible `Claimant::Source` assertions into fandom/character/relationship/tag nodes and is idempotent. Tests 2/2 SQLite and 2/2 PostgreSQL; dry-run mutant `left: 7 / right: 0`, restored from /tmp. Live backfill not run; like counts still blocked by Pawchive's API.

## 2026-11-20 — M64-14 served-feed rerank shipped

The discovery feed now reranks its final candidate order against the signed-in reader's fandom signals when local Ollama is configured (`DARKHOLD_OLLAMA_URL`, `DARKHOLD_OLLAMA_MODEL`). It runs after the pull histogram and returns the caller's order on unset config, no taste profile, anonymous reader, provider failure or DB failure. New `work_summaries_for` reads summaries on both engines; provider calls carry a 2-second timeout.

Evidence: `crates/app/tests/m64_14_feed_embedding.rs` 2/2 on SQLite and 2/2 on PostgreSQL. The fake provider moves the matching work first, and the mock HTTP endpoint proves the served feed calls the configured provider. Removing the `feed_for` call failed with `the served feed never called the configured provider`; restored from `/tmp/m64-14-feed-wiring-clean.rs`. Clippy `-D warnings` exit 0.

## 2026-11-20 — M45-43 closed by live slash-command proof

Discord bot redesigned to Ascend-style signed interactions. `/darkhold help` works in Gaming Omniverse; endpoint saved and verified; MESSAGE_CONTENT off. Icon and deployment evidence are in the darkbot repo.

## 2026-11-20 — M45-74 closed

Owner accepted the sidecar census. Existing `seed read-list` write path proved by its acceptance suite (1/1) with provenance mutant red/restored. No census values recorded in the repo.

## 2026-11-20 — M64-14 Ollama provider shipped

Local Ollama `/v1/embeddings` adapter is wired with env config, model naming and degrade-on-failure. Mock HTTP test 2/2; empty-vector mutant red/restored. Served-feed reranking remains.

## 2026-11-20 — owner unblocks recorded; M63-25 closed

Owner decisions: rename M63-25; Ollama endpoint for M64-14; authorize M63-32 source re-fetch; accept M45-74 census; keep M69-24 held on the foreign shared-crate checkout; remove the >=8 GB deploy gate. M63-25 audit test 1/1 with wording mutant red/restored. Other decisions are recorded in `docs/DECISIONS.md` and the Blocked table.

## 2026-11-20 — all remaining rows blocked; M69-24 condition refined

Suki is clean and already depends on `polaris-taste-source`, so that half of M69-24 cleared. The shared crate itself now has uncommitted `Cargo.lock` and five source files from another session. M69-24 clears when that checkout is committed or stashed; then one versioned passport schema can be added in the shared crate and adopted by both products. Every other remaining row is still blocked; halted per §2.1.

## 2026-11-20 — M29-08 closed

Representative title and body are proven immutable against later joiners; rewrite mutant red/restored. All §29 slices shipped (rate limit, local clustering, frozen text, least-compared arena) on top of M45-01/M45-D00.

## 2026-11-20 — M29-08 least-compared arena shipped

`arena_candidates` now orders by `matches_played ASC, RANDOM()` on both engines. Store 1/1 SQLite + 1/1 PG; random-only mutant red/restored. Only the explicit frozen-representative-text guard remains.

## 2026-11-20 — M29-08 clustering shipped

Suggestions now attach to the closest idea-stage card via shared local Jaccard, with `clustered_by` distinguishing exact-title, local-jaccard and new-card; representative titles are not rewritten. Domain 1/1, store 1/1 SQLite + 1/1 PG, mutant red/restored. Remaining: frozen representative text and least-compared arena.

## 2026-11-20 — M29-08 suggestion rate limit shipped

`[roadmap].max_suggestions_per_day` defaults to 3 and is enforced through a two-engine `count_suggestions_since`. Count 1/1 SQLite + 1/1 PostgreSQL, mutant red/restored, config 76/76, clippy clean. Remaining: clustering, frozen representative text, least-compared arena.

## 2026-11-20 — M44-02 closed, M29-08 remaining scoped

M44-02 was already delivered as M45-01/M45-D00: six roadmap routes, MaxDiff→Elo, 55-test acceptance suite. Added a retired-doc-title alias so the closed row stops generating an idea; catalogue 93 ideas, ideas test 3/3. M29-08 keeps only the §29 additions — suggestion rate limit, clustering, frozen representative text, least-compared arena — and those are the next slices.

## 2026-11-20 — M66-08 local edges shipped

`dh share-queue --queue FILE suggest --for PATH` derives recommendations from co-queued paths on this device only; no network. Targeted share suite 6/6, mutant red/restored, clippy clean. No full gate per owner rule. M69-24 is blocked until the suki checkout is clean (foreign uncommitted migration/service edit).

## 2026-11-20 — M66-08 offline queue shipped

`dh share-queue --queue FILE add|list|drain` queues direct-share paths locally with no network call; `drain` keeps unreachable items. Queue file mode 0600 because the URL is a bearer capability. Tests 5/5 including traversal guard mutant red/restored; First full gate failed on roff-escaped `share\-queue` in the man page and a stale M71-07 idea row; test normalised, catalogue regenerated to 94 ideas, targeted tests green. Retry stopped by owner efficiency correction (`proc_bd3f087f86a4` killed): no more hour-long gates mid-turn. Targeted share 5/5, completions 4/4, ideas 3/3 are the evidence. Row remains planned for local edges and the later seeding threat model.

## 2026-11-20 — M71-07 closed by census

Four admin SPA surfaces, all with `StatusMark` and `AlertBar`; no reader-facing component imported by the console. `/admin` is a server document with live counts, named red states with fix links, and 404 for non-operators. Evidence: admin_overview 1/1, frontend 33/33, route_inventory 6/6, ideas 3/3, full gate `/tmp/gate-all-m71-14-close-bc48e323.log` green. Live deploy remains under the host-memory block.

## 2026-11-20 — M71-14 closed

Inline typography edits now offer "Set as default", and the gravity dial reports its level with a bodyless reset. RED first for both, GREEN ReaderSettings 2/2 and gravity 1/1 SQLite + 1/1 PostgreSQL; dirty-always-false and source-always-instance mutants red/restored. First full gate `24d35749` failed only on the now-built M71-14 idea row; catalogue regenerated to 96 ideas and targeted `ideas_match_requirements` 3/3. Full retry `/tmp/gate-all-m71-14-close-bc48e323.log` `GATE_ALL_EXIT=0` at `bc48e323`. Live deploy remains under the host-memory block.

## 2026-11-20 — M71-14 typography UI and bodyless reset

The provenance rows are now visible in the reader settings and their Reset button calls `DELETE /api/v1/settings/typography`; a version-0 reload applies instance defaults. RED first for both route and component, GREEN 1/1 SQLite + 1/1 PostgreSQL, route_inventory 6/6, ReaderSettings 1/1; both mutants red/restored. Full gate `/tmp/gate-all-m71-14-ui-defa0933.log` `GATE_ALL_EXIT=0` at `defa0933`. The "set as default" inline-change affordance remains in the row; deploy stays under the host-memory block.

## 2026-11-20 — M71-14 typography provenance and reset

`GET /settings/typography` now names each field's level; `PATCH` accepts `{reset:true}` and deletes the account row through the existing reset function rather than writing defaults under an account source. RED first, then 1/1 SQLite + 1/1 PostgreSQL; two valid mutants red/restored from `/tmp/m71-14-typography-clean.rs`. Full gate `/tmp/gate-all-m71-14-typography-e50b639b.log` `GATE_ALL_EXIT=0` at `e50b639b`. UI affordance remains in the row. Deploy stays under the host-memory block.

## 2026-11-20 — M71-14 per-work provenance slice

`GET/PUT /feedback/preferences/works/{id}` now reports each field's source and a reset for an explicit per-work override. RED first, then 1/1 SQLite + 1/1 PostgreSQL; source mutant red/restored from `/tmp/m71-14-clean.rs`. Full gate `/tmp/gate-all-m71-14-provenance-67e523c6.log` `GATE_ALL_EXIT=0` at `67e523c6`. Typography/gravity and the UI affordance remain in the row. Deploy stays under the host-memory block.

## 2026-11-20 — M71-07 economy register added

`AdminEconomyFlows` now feeds the shared `AlertBar`: an undeclared credit source is named with its next step and a Fix link to the unclassified table. RED 1/10 before implementation, GREEN 10/10, condition mutant RED 2/10 and restored from `/tmp/m71-07-clean.svelte`. No new API or store query. Full gate `/tmp/gate-all-m71-07-economy-5a56e16c.log` `GATE_ALL_EXIT=0` at `5a56e16c`. Live deploy shares the M64-15 host-memory block.

## 2026-11-19 — M70-13 orphan ratchet 27 → 26

Deleted `external::rebind_bot_token`: no app caller, and its own history says it used to rewrite a registration's credential on every confirmation. Keeping a stable registration is the multi-link guarantee, so the right pass was deletion, not a new operator door. Ratchet was RED first (1 passed, 1 failed), GREEN after baseline regeneration (2/2, 26 orphans); re-add mutant RED and clean restore GREEN from `/tmp/m70-13-clean.rs`. Full gate `/tmp/gate-all-m70-13-60251e45.log` `GATE_ALL_EXIT=0` at `60251e45`. First gate `fb888642` failed only on two now-built idea rows; regenerated catalogue and targeted idea suite 3/3 before retry. No live surface moved; no deploy.

## 2026-11-19 — M64-15 closed

`POST /api/v1/operator/experiments/{surface}/preview` accepts `{pseud, algorithms?}` for `discover.feed`, runs the chosen reader's taste ranker on the read side, and writes no arm, impression, shadow sample or slot. Both engines 3/3, arm-guard mutant red/restored from `/tmp/m64-15.bak`. Final full gate `/tmp/gate-all-m64-15-retry-a187730c.log` `GATE_ALL_EXIT=0`, all eight stages plus ledger/repo green. The first gate failed only on the missing pre-existing `DARKHOLD_JOBS_TEST_DSN`; targeted CLI retry 117/117. Ledger closed; deploy is BLOCKED on host memory, not code: named dump `/personal/backups/darkhold-20261119-224442-d80c113d.dump` verified `TABLE_DATA=411`; estate build was SIGTERM'd by earlyoom with rustc at 6.9 GB RSS and 1.5 GB available. Clears at ≥8 GB available with no foreign compiler/crawler, or owner authorises a lower-peak profile. Next unblocked row: M71-07..

## 2026-11-19 — M70-14 closed against the existing worker

The requirement was already satisfied by `crates/app/src/worker.rs` and `webhook_delivery.rs`; the ledger now records that rather than opening a second outbound path.

## 2026-11-19 — M64-14 embedding domain slice

Summary-first selection, kernel dense cosine, and degrade-to-disabled ranking shipped at `5a4d72f2`; full gate green. Not wired to a feed because no provider is configured — the row remains planned for the adapter and served surface.

## 2026-11-19 — M64-13 ledger close

The engagement-overlap row was already deployed at `0.1.0+64c30a83` with a green full gate, but its ledger status stayed `planned`. Corrected to `implemented-verified-e2e` with the existing gate and dump evidence.

## 2026-11-19 — M70-13 orphan pass and reserved decisions

28 → 27 orphans; full gate green at `41da552a`. M63-33, M71-20 and M71-03 closed by recorded decisions. M45-43 waits only on the Discord portal intent toggle and a guild invite.

## 2026-11-19 — M63-23 local operator dump and health shipped

`dh admin backup --to -` and `dh admin health` are implemented. Full gate green at `8be69b22`. The first gate failed on stale built-idea rows after M73-03/M73-04 closure; regenerated catalogue and re-ran green.

## 2026-11-19 — owner unblocks

Discord credential stored out-of-tree and verified; darkbot gateway wired and reached READY, with MESSAGE_CONTENT opt-in until the developer portal enables it. Ascend unfrozen and adopted `polaris-affinity` by deletion. `polaris-eval` drift fixed and orbital adopted the shared affinity arithmetic. No darkhold deploy: these are separate products.

## 2026-11-19 — M71-13 coverage provenance split shipped

Dimension coverage now splits works into hosted, referenced and known using the same rules as a work's provenance badge. The numbers come from the existing one-statement aggregate on both engines; the tag/fandom API and the document tag page publish the same words.

Decision: no separate fandom/source document route exists here, so the shared `coverage` object is the source of truth and no second split was hand-written.

Proof: two-engine DB 1/1, API/document 3/3, hosted-predicate mutant red/restored, full gate `/tmp/gate-all-m71-13-close-f6e4aceb.log` `GATE_ALL_EXIT=0`, deploy `0.1.0+f6e4aceb` with named dump `TABLE_DATA=411`, estate `ESTATE_DEPLOY_EXIT=0`, unit active.

## 2026-11-19 — M64-13 engagement-overlap door shipped

`GET /api/v1/works/{work_id}/engagement-overlap` publishes the size of the intersection of two works' reader clusters, after the `K_OTHERS = 10` floor. Below-floor answers are `{fewer_than:10}` and no reader id leaves the database. The row remains partial until the query is wired into the three named ranking surfaces.

Proof: both-engine DB test 1/1, route test 1/1, route inventory 6/6, floor mutant red/restored, full gate `/tmp/gate-all-m64-13-64c30a83.log` `GATE_ALL_EXIT=0`, deploy `0.1.0+64c30a83` with named dump `TABLE_DATA=411`, estate `ESTATE_DEPLOY_EXIT=0`, unit active.

## 2026-11-19 — M64-12 co-read transitions shipped and deployed

`GET /api/v1/works/{work_id}/also-enjoyed` is live. It derives aggregate co-read edges from signed-in reading sessions, excludes sub-30-second legs, and applies a distinct-reader floor before reporting an edge. The only writer of the source table requires a signed-in pseud; a future bot writer would need an explicit exclusion here.

Proof: both-engine DB test 1/1, route test 1/1, route inventory 6/6, 30-second mutant red/restored, full gate `/tmp/gate-all-m64-12-946f18f9.log` `GATE_ALL_EXIT=0`, deploy `0.1.0+946f18f9` with named dump `TABLE_DATA=411`, estate `ESTATE_DEPLOY_EXIT=0`, unit active.

## 2026-11-19 — M66-08 direct-share local text search shipped

`dh share` now answers `?q=needle` on the capability URL with bounded local text search over the shared directory. Real HTTP test 2/2; query-ignoring mutant red/restored. No deploy (CLI only). M71-14, M64-12 and M64-13 blocks with exact clearing conditions were written into the roadmap.

## 2026-11-19 — M71-07 media health alert bar shipped

The media health console names its red states in the operator alert bar: failing providers by name and dead links with the window date. Fix links reach the existing panels; no automatic repair or new action was invented. `AdminMediaHealth 6/6`, frontend gate ok, mutant red/restored. Row stays planned for remaining console surfaces.

## 2026-11-19 — M66-08 direct file share shipped

`dh share --dir DIR` serves the reader's own files directly under a per-run random URL capability. Loopback is the default; `--lan` is an explicit exposure choice. No relay, DHT, discovery, global namespace or site account. Real HTTP test 1/1; wrong-token mutant red/restored. Row stays planned for the remaining local-engine and seeding milestones.

## 2026-11-19 — M63-25 `dh audit` CLI clause shipped

`dh audit --since 7d` now works: relative windows are resolved client-side to RFC 3339 because the server deliberately refuses `7d`. The text output says "what your account did" and names the missing token attribution rather than pretending the schema has it. Fake-origin test 1/1, unit 1/1, mutant red/restored. Row stays planned for the DDL/backfill decision that would add a token id to the write path.

## 2026-11-19 — M71-13 fandom facet coverage line shipped

The fandom facet leads with `N of M works are tagged (P%)` from the API's existing aggregate, not a typed-in headline. No API or store change. `FacetPanel 4/4`, `gate.sh frontend ok`; percentage mutant red/restored. Row stays planned for the hosted/referenced split, which needs an origin concept first.

## 2026-11-19 — M64-11 lists-containing door shipped

`GET /api/v1/works/{work_id}/lists` is live. It answers the `story.lists_containing` registry surface from the existing `user_lists`/`user_list_members` adjacency, publishing only public lists. No new table, migration, config key or session is needed, and private lists are not named or counted.

Proof: two-engine DB test and route test green, visibility mutant red/restored, route inventory 6/6, full gate `/tmp/gate-all-m64-11-fdc22bd1.log` `GATE_ALL_EXIT=0`, live HTTP 200 probe, deploy `0.1.0+fdc22bd1` with named dump `TABLE_DATA=411`, estate `ESTATE_DEPLOY_EXIT=0`, unit active.

## 2026-11-18 — M64-09 taste gravity on the remaining rails shipped

`GET /works/{id}/similar` and `GET /api/v1/library/because-you-shelved` now apply the same bounded taste-gravity mixture as the feed. A shared helper resolves the surface's knobs, the reader's dial and the reader's own shelf signal, then reorders the engine's output without filtering it or changing any score. Anonymous callers and failed signal reads keep the original order. No new route, schema, config key or deploy-time migration.

Proof: pure gravity tests 2/2, reader_surface/library suites green, zero-strength mutant red and restored, full gate `/tmp/gate-all-m64-09-47e855dd.log` `GATE_ALL_EXIT=0`, deploy `0.1.0+47e855dd` with named dump `TABLE_DATA=411`, estate `ESTATE_DEPLOY_EXIT=0`, origin/edge build verified, unit active.

## 2026-11-18 — M64-08 fandom graph surfaces shipped and deployed

Two new anonymous API doors reach the operator's declared map: `GET /api/v1/tags/{tag}/cross-fandom?from=<fandom>` and `GET /api/v1/authors/{author}/similar`. Both publish the map version and empty lists rather than 404 for unmapped inputs. The trope door requires `from` because a trope alone does not name a source fandom; the author door derives source fandoms from published/public works and excludes the source author. Both queries exist for SQLite and PostgreSQL, carry the operator's edge weight through, and never expose private or draft works.

Proof: route tests 3/3, DB 4/4 on both engines, route inventory 6/6, source-author-exclusion mutant red and restored, full gate `/tmp/gate-all-m64-08-d9e3519f.log` `GATE_ALL_EXIT=0`, deploy `0.1.0+d9e3519f` with named dump `TABLE_DATA=408`, estate `ESTATE_DEPLOY_EXIT=0`, origin/edge build verified, unit active.

M64-06 was demoted: `work_tags` joins zero engaged rows, so the map cannot be proven through a WorkTags surface until M63-32's backfill lands. The `m65_module_host` idea floor moved from 100 to 95 after three legitimate retirements; adding a requirement only to keep a parser floor green would have been worse.

## 2026-11-18 — SSHFS mirror cleared

`/home/alvaro/code/rust/darkhold` fast-forwarded to `66aad53d` and is clean. The earlier `folio_wait_bit_common` hang did not recur after `origin/master` was fetched with `GIT_CONFIG_GLOBAL=/dev/null`; only the `merge --ff-only` needed a longer timeout (90s). No remaining mirror block.

## 2026-11-18 — M63-30 Calibre interop shipped

`dh lib --calibre <path>` reads a Calibre `metadata.db` read-only and emits the seed grammar `darkhold seed read-list` already parses. Rated books only, stable author order, 0–10 ratings left unchanged so the server remains the only owner of star conversion. The default prints a preview; `--out <path>` writes the same text locally. No crate/RPC link, no HTTP route, no schema change, no deploy.

Proof: full gate `/tmp/gate-all-m63-30-063badea.log` `GATE_ALL_EXIT=0`, all eight stages ok at `063badea`; integration 1/1 with a source-DB byte-hash check; unit 1/1; separator mutant red and restored from `/tmp/dh-calibre.bak`; clippy clean.

## 2026-11-18 — M63-26 `dh stats` shipped

`dh stats --by week|year [--year YYYY] [--share]` reads two private surfaces the site already has: `GET /api/v1/me/streak` for current/longest streak and freezes, and `GET /api/v1/me/passport` for the origin-signed contribution snapshot. The passport payload is base64url-decoded locally; the CLI does not restate a signature check that belongs to the receiving instance. `--share` drops handle, origin and exact issue time and keeps totals only. No new route, schema, migration or deploy.

The power-user sweep's "operation log (imports, tags applied, reports filed)" wording has no schema behind it in either engine; works/revisions/comments are the counts that exist. Recorded in the roadmap so a future operation-log surface can replace the adapter instead of being duplicated.

Proof: full gate `/tmp/gate-all-m63-26-ba364ea5.log` `GATE_ALL_EXIT=0`, all eight stages ok at `ba364ea5`; integration 3/3, unit 3/3, identity-leak mutant red and restored from `/tmp/dh-stats.bak`, clippy clean.

## 2026-11-18 — M63-29 `dh tui` shipped

`dh tui` is now a command in the same binary, compiled only with `--features tui`. Without the feature it exits 2 with a sentence naming the missing feature; with it, an alternate-screen prompt dispatches each line back to `dh --json`, so the query grammar, saved views and exit codes are not restated. `tui` inside the prompt is refused by name; `q` restores the terminal. Default-feature refusal 1/1; `tui`-feature integration 2/2 and module 2/2; the feature-gate mutant (exit 0 instead of 2) reddened the refusal test and was restored from `/tmp/dh-tui.bak`. Full gate: `/tmp/gate-all-m63-29-18edf198-jobsenv.log` ended `GATE_ALL_EXIT=0`, all eight stages ok, with `DARKHOLD_JOBS_TEST_DSN` set for the concurrently merged row 409 A3. No deploy: feature-gated CLI only. M73-03 and M73-04 remain Blocked with their clearing conditions.

## 2026-11-18 — concurrent jobs row integrated into the CLI layering gate

A concurrent session pushed `a8a6b8b5` (row 409 A3) during the M63-29 full gate, adding `darkhold-db` and a path dependency on `polaris-jobs` to the CLI. That made `layering` red and the path unavailable in this checkout. The shared crate exists on the thinkcentre mount, so `/home/alvaro/code-local/estate/crates` was symlinked to `/home/alvaro/mnt/thinkcentre/personal/documents/code/estate/crates` (environment fix, not a repo change). `layering.rs` now permits `darkhold-db` only when every import is confined to `src/jobs.rs`; the new guard reads the manifest and the source files. Targeted suite: 3/3. No other session work was reverted.

## 2026-11-25 — H1/H3 closed; M45-76 and M45-77 deployed

Release build from `d2b972b7` with `LTO=off`/`codegen-units=16` finished in 3m16s with both
app and CLI exits 0. Frontend rebuilt first (`index-DeJTFeVo.js`, `✓ built in 19.93s`) and the
served bundle matches `frontend/dist`. A works-only dump was verified before DDL; migrations
0218 and 0219 applied (216 total). Live meta is `0.1.0+d2b972b7` with
`works.auto_abandon_after_months=4`; 15,220 abandoned works carry a seeded
`completion_marked_at`; the trope proposal and completion tables exist. Public
`GET /api/v1/tropes/proposals` returns 200 with an empty list, while the sweep, vote and
completion doors answer 401 anonymously. The staged public probe was fixed after its first
live run exposed a shell-quoting `NameError`, then printed the five seed groups. Lifecycle
units are installed under the user manager with the timer disabled, per the plan's dry-run
rule. The three build swapfiles were deleted. The only M45-77 half still open is a real
third curator: the two eligible accounts plus fixture TL1-2 accounts cannot form an
independent quorum. TA3-2 remains queued (15,055 jobs / 14,338 imports) and AO3 still answers 429.


## Canonical scraper adoption (2026-11-26)

Commit 6c9e2469: AO3 work metadata parsing now comes from the family
`fanfic-scrapers` library (2db9be6). Darkhold retains wall detection, chapter
index keys, UTC date policy, source manifest and body sanitisation. Targeted
verification: `cargo test -p darkhold-scrapers --test ao3_fixtures` → 11 passed,
0 failed. No deploy accompanied this refactor; the live binary is unchanged.

## 2026-11-26 — R-01 landing review (fd4e68ff)

Roadmap has no unblocked rows, so review rows began. R-01 audited `/` in a real browser at desktop and phone width,
wrote GOOD/BAD/UGLY/SUGGESTION, then fixed only document-owned defects: grouped counts, two-part metadata groups that
cannot orphan the rating, 44px body links, an accented Search button, one Sign in door, a clearer `Start reading`
heading, and an in-document docs link. Estate-chrome defects (invisible Polaris wordmark, unlabeled icons) are logged
as SUGGESTION for the estate owner rather than overridden from this repo. Before/after and mutant evidence are in
`docs/reviews/r01-landing.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-02 library review (8651de6f)

Took the next review row after R-01. Audited `/library` signed out and signed in at desktop and phone width, wrote
GOOD/BAD/UGLY/SUGGESTION, then fixed only Darkhold-owned SPA defects: the 0-work page now hides filters, maintenance
links, new-shelf form and storage telemetry and offers one primary `Import a work`; the signed-out goal link and the
signed-in ring link are 44px targets; and the `Writing as @handle` status is one ellipsised flex line with a full-handle
title. Estate-bar duplication and its intermittent shadow-root error are logged as SUGGESTION, not overridden here.
Evidence is in `docs/reviews/r02-library.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-03 discover review (b56e69bd)

Took the next review row after R-02. Audited `/discover` at desktop and phone width, wrote GOOD/BAD/UGLY/SUGGESTION,
then fixed only Darkhold-owned SPA defects: the eyebrow no longer repeats the title, it carries the server's own
reason, author and match percent; titles are underlined links; the feed has an honest end line; and the sort control
is labelled `Order` on this surface. The all-one-author feed and repost duplicates are data/ranking issues recorded
as SUGGESTION, not guessed away in the client. Evidence is in `docs/reviews/r03-discover.md`; the row is Done in
`docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-04 search SPA review (3e647694)

Took the next review row after R-03. Audited `/search` via in-app navigation at desktop and phone width, default and queried, wrote GOOD/BAD/UGLY/SUGGESTION, then fixed only Darkhold-owned surface defects: a stacked histogram on phones, grouped counts in both the client and server gap sentences, an honest `Counts:` age, 44px result links and a `Results` heading. The single-author/zero-points feed remains a data/operator SUGGESTION, not a client-side invention. Evidence is in `docs/reviews/r04-search.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-05 work/reader review (b80ceb7b)

Took the next review row after R-04. Audited a published work page and its first reader unit at desktop and phone width, wrote GOOD/BAD/UGLY/SUGGESTION, then fixed only Darkhold-owned rendering: importer markup is stripped from summaries before text output, counts are grouped, rating/language are humanised, navigation links reach 44px, and a leading imported title that repeats the reader bar is removed. Triple chapter headings, a malformed source URL and placeholder copy are importer data and stay SUGGESTION. Evidence is in `docs/reviews/r05-work-reader.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-06 sign-in review (52061b82)

Took the next review row after R-05. Audited `/sign-in` signed out at desktop and phone width, default and error state, wrote GOOD/BAD/UGLY/SUGGESTION, then fixed only Darkhold-owned SPA defects: centring the form, enlarging secondary links, removing the false link underline from the Polaris button, moving password recovery beside the field and suppressing the header/nav sign-in button on this route. Technical error codes and estate chrome remain separate-owner SUGGESTION. Evidence is in `docs/reviews/r06-signin.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-07 roadmap review (e1c5b05f)

Took the next review row after R-06. Audited `/roadmap` at desktop and phone width across Board, Arena and Changelog, wrote GOOD/BAD/UGLY/SUGGESTION, then fixed only Darkhold-owned SPA defects: 44px underline tabs, a centred bordered board empty panel with a primary sign-in CTA and a secondary arena link, and a primary arena sign-in button. Empty data was left empty. Evidence is in `docs/reviews/r07-roadmap.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-08 community review (74e60363)

Took the next review row after R-07. Audited `/community` signed out and signed in at desktop and phone width across all four tabs, wrote GOOD/BAD/UGLY/SUGGESTION, then fixed only Darkhold-owned SPA code: a bordered 44px sign-in gate (shared by nine pages), 44px tabs, a labelled 44px forum filter and a real 44px Search posts link. Estate chrome and missing forum metadata remain separate-owner/data SUGGESTION. Temporary session deleted. Evidence is in `docs/reviews/r08-community.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — R-09 docs review (ebb7bfc6)

Took the final review row after R-08. Audited `/docs` and one article at desktop and phone width, wrote GOOD/BAD/UGLY/SUGGESTION, then fixed only Darkhold-owned SPA code: removed a duplicated intro, made TOC rows real 44px anchors with generated heading IDs, trimmed index summaries at word boundaries, used two columns on wide viewports, and raised body/breadcrumb links to 44px. Remaining small items are estate chrome and static `kbd` chips. Evidence is in `docs/reviews/r09-docs.md`; the row is Done in `docs/reviews/page-review-queue.md`.

## 2026-11-26 — FS-02 reviewed role metadata (fdda05dd)

Took the now-unblocked roadmap row. The owner authorised deriving roles from fic bodies rather than supplying an export, so I reviewed three real works and recorded only explicit evidence in `docs/fs02-reviewed-roles.md`. Migration 0221 stores six curated role nodes, protagonist/POV claims and eleven role joins through the existing canonical-entity schema on both engines; unobserved roles stay absent. SQLite and PostgreSQL proofs both passed, and a mentor→narrator mutant failed. Live migration applied: 6 role nodes, 11 joins, home 200. TA3-B3 remains blocked: the saved Darkhold vault login for the supplied identifier returns `AUTH_REQUIRED`, and the pasted credential was not used; exact unblock is an updated saved vault login or an out-of-tree credential file, owner: the user.

## 2026-11-26 — TA3-B3 auth attempt (this commit)

Tried every saved Darkhold vault login and a fresh masked-save entry. Each `browser_vault fill` filled only `#sign-in-email` (26 chars) and left `#sign-in-password` empty, so submission returned `AUTH_REQUIRED` every time; focusing the password field first made no difference. The `Continue with Polaris` path reaches `id.polarisocial.xyz`, which has no saved login in the vault. No `Critical_Nexus` credential file exists under `/personal/secrets` or `~/.secrets`. The credential pasted in chat was not used, echoed or stored. Exact unblock, owner: user — create an out-of-tree mode-600 env file on thinkcentre with `DARKHOLD_EMAIL=Critical_Nexus@example.com` and `DARKHOLD_PASSWORD=<current password>`, then tell me only the path; or enter the current password in a masked vault prompt that actually stores a non-empty password. The 53 candidate works are already in `docs/ta3-b3-rating7plus-chosen.txt`.

## 2026-11-26 — TA3-B3 throwaway-account proof (5d91b65f)

Owner authorised a generated throwaway account instead of the stale personal login. Created random credentials in a mode-600 scratch file (never printed, never in the repo), registered through `/api/v1/auth/register`, and POSTed kudos with the session's `darkhold_csrf` cookie echoed in `x-csrf-token`. The endpoint rate-limited at 25/minute; retries with a 65s wait completed the remaining three. Live DB proof was `53/53` kudos on the throwaway account before erasure. The account was then erased through `/api/v1/me/erasure` with `confirm_handle`; the response was `200 deleted=true`, the credential file was deleted, and a final census showed `0` throwaway pseuds and `0` throwaway kudos. This closes the row as a capability proof: the persistent favorites are intentionally gone because the throwaway was removed, as the owner requested. No credential value entered the repo or conversation.

## 2026-11-26 — More-menu overflow and cross-source filters

Owner reported that the desktop `More` dropdown ran past the bottom of the viewport, and asked for a live test of a multi-source fanfic query: several tags, >30k words, English, and no source update for at least three months.

The menu's `NavMenu.svelte` fixed panel was clamped on X only. `clampPanel` in `lib/nav-menu-clamp.ts` now clamps both axes and keeps a taller-than-viewport panel at the 8px margin; `.panel.floating` also gets `max-height: calc(100vh - 16px)` and `overflow-y:auto`. `NavMenu` 16/16 passed. A first attempt exported the clamp from a Svelte `<script module>`; that hung Vitest, so the pure function lives in its own `.ts` file.

The search capability was already present: `tag:`, `words:>`, `language:` and `source_updated:<=-3m` compose in the shared AST query. Live API returned four stale, >30k, English hits for `(tag:apocalypse OR tag:reincarnation OR tag:isekai OR tag:"time travel")`; the same query without the stale filter returned 100 hits across `archive` (96) and `pawchive` (4). `crates/db/tests/cross_source_tag_filters.rs` now proves the combination on SQLite and PostgreSQL with three sources, and a fresh-clock mutant admitted the third work and was restored.

AO3's document-text tag fallback was also applied live: 2,082 works, 52,382 assertions, and the probe work went from 0 to 54 tags. Source-date coverage remains uneven (ao3 55/2,995, archive 0/28,488, pawchive 26,655/26,858), so stale-date results are dominated by sources that actually carry a source clock. That is a data-coverage limit, not a query limitation.

Final live DOM after `24e5b2cd`: More panel `y=8 height=684 bottom=692` in a 700px viewport (unclamped would have bottomed at 748); Search help button 44px and dialog opens; footer Radio has its tagline; zero Darkhold page errors. `App` 15/15, `NavMenu` 16/16, `Docs` 5/5, `svelte-check` 0 errors/10 warnings. The remaining page error is the separately owned estate `attachShadow` duplicate.

## 2026-11-26 — UIR-0 checkpoint (6dee3208)

- `crates/app/src/routes/landing_page.rs`: shelf byline now projects `public_contributors(work.id)` with the work-page display-name/role rule instead of `find_pseud(owner_pseud_id)`.
- `crates/app/tests/landing_page.rs`: fixture has one hidden owner pseud and one public contributor; assertion requires `by Public Writer` and forbids `by hollowgast`.
- `frontend/src/styles/reader.css`: faded reader-control floor `0.14 -> 0.62` (line 441).
- RED after fixing fixture order: `test result: FAILED. 4 passed; 1 failed`, `RED2_EXIT=101`.
- GREEN: `test result: ok. 5 passed; 0 failed`, `GREEN2_EXIT=0`.
- Mutant `Public Writer -> Public Writeq`: `test the_landing_page_is_a_document_with_no_script ... FAILED`, `test result: FAILED. 4 passed; 1 failed`, `MUT_EXIT=101`; restored.
- First RED attempt failed earlier on a fixture-order FK error (`code: 787`, `2 passed; 3 failed`); that was fixed before the real RED.
- Live DOM proof at 1440/390 and the validated contrast canary are still UIR-6; no build or deploy was run for this checkpoint.
- Roadmap UIR-0 row marked done; DECISIONS records the projection decision. XW-1 and the injected Polaris bar untouched.

## 2026-11-26 — UIR-1 checkpoint (e410e983)

- `crates/app/src/routes/document.rs`: added `SITE_NAV`, `SITE_NAV_CSS`, `shell_active`, `site_nav_html`, `emit_site_nav` and two unit tests. One Darkhold nav, one `aria-current="page"`, one `Sign in` control, no script.
- `crates/app/src/routes/landing_page.rs`, `search_page.rs`, `work_page.rs`: nav wired before `main`; active states Shelf, Search, Discover respectively. The injected bar and body flags are unchanged.
- `crates/app/tests/{landing_page,search_page,work_page}.rs`: assert the nav, the active state and the single account control. Two stale R-05 assertions corrected.
- RED: `error[E0432]: unresolved import super::site_nav_html`, `RED_EXIT=101`.
- GREEN: unit `2 passed`, landing `5 passed`, route_inventory `6 passed`, search `3 passed`; work `6 passed` after stale assertions, `WORK2_EXIT=0`.
- Mutant `==` -> `!=` on the active comparison: `only_the_current_destination_is_marked ... FAILED`, `test result: FAILED. 1 passed; 1 failed`, `MUT3_EXIT=101`; restored.
- Public-host `polaris-chrome` count and the 1440/390 DOM checks are still UIR-6; no build or deploy was run for this checkpoint.

## 2026-11-26 — UIR-2 checkpoint (ba8b2a96)

- `crates/app/src/routes/landing_page.rs`: pure `availability()` helper; each shelf row now carries `Readable here` or `Reference only · text not held` with the same word-boundary separator as the other meta spans.
- `crates/app/src/routes/search_page.rs`: each result prints `Source: <key>` and, when present, the source clock; absent evidence prints `source unmeasured`. `Status:` remains separate.
- `frontend/src/lib/components/WorkRow.svelte` and `WorkCard.svelte`: `availability` prop defaults to `unmeasured`; a missing prop renders the word, never an empty span.
- Svelte RED `4 failed | 9 passed`, GREEN `13 passed`; Rust RED `3 passed; 2 failed`, GREEN landing `5 passed` and search `3 passed`, `GREEN_EXIT=0`.
- Mutant `Some(_)` -> reference-only words: landing `4 passed; 1 failed`, `MUT_EXIT=101`; restored.
- The live DOM proof stays in UIR-6; no build or deploy was run for this checkpoint.

## 2026-11-26 — UIR-3 checkpoint (f2278885)

- `crates/app/src/routes/work_page.rs`: added the four-block dossier with eleven fixed facts, two decision lists, a named biggest-unknown line and a link to `/exports`; characters and relationships are read from the claims tables and counted, never guessed.
- `crates/app/src/routes/document.rs`: added scoped dossier CSS to the shared document shell.
- `crates/app/tests/work_page.rs`: asserts all four labels, `unmeasured`, and no duplicated `Work facts` heading.
- RED `test result: FAILED. 5 passed; 1 failed`, `RED_EXIT=101`; GREEN `work_page 6 passed`, `route_inventory 6 passed`, `GREEN_EXIT=0`.
- Mutant `Work facts` -> `Work factz`: `5 passed; 1 failed`, `MUT_EXIT=101`; restored.
- The live work-URL fetch of all four labels stays in UIR-6; no build or deploy was run for this checkpoint.

## 2026-11-26 — UIR-4 checkpoint (f844a16d)

- `crates/app/src/routes/search_page.rs`: added the `Constraints` disclosure with named GET fields, closed sort vocabulary, grammar-term composition, `SearchFilters` bounds/rating, `422` unknown-sort response, named degradation for unsupported anonymous constraints, and zero-result recovery naming the narrowest active constraint.
- `crates/app/tests/search_page.rs`: asserts all named fields, the `422` sort error naming `nope`, and `source=nowhere` in the recovery sentence.
- RED `3 passed; 3 failed`, `RED_EXIT=101`; first GREEN attempt named `score` as an invalid backend sort and was corrected to `popularity|newest|title`.
- GREEN `search_page 6 passed`, `m71_15_search_state 4 passed`, `GREEN2_EXIT=0`.
- Mutant `Remove the last constraint` -> `Remove a constraint`: `5 passed; 1 failed`, `MUT_EXIT=101`; restored.
- Live `/search` URL checks remain in UIR-6; no build or deploy was run for this checkpoint.

## 2026-11-26 — UIR-5 checkpoint (d652c834)

- `frontend/src/lib/state-copy.ts` holds the six accepted sentences; `WorkEditor.svelte`, `autosave.ts`, `affinity.rs` and `gravity_dial.rs` now use them.
- `WorkRow.svelte` uses the degraded sentence for reference-only and `Hosted, access needed` for hosted-but-restricted; `community.rs` says a topic is closed to new replies.
- Vitest RED `1 failed | 4 passed`, GREEN `14 passed` across state-copy, WorkRow and autosave.
- `cargo check -p darkhold-app` finished with `CHECK_EXIT=0`.
- Exact grep for `coming soon|locked` leaves only comments, JSON field names and Rust field names; no product-facing sentence uses either word.
- Live copy spot-check remains in UIR-6; no build or deploy was run for this checkpoint.

## 2026-11-27 — UIR-6 checkpoint

- Deployed the whole UIR series at `98f64f3f`: Vite `✓ built in 18.60s`, release build `BUILD_EXIT=0` in 17m00s, `MIGRATE_STATUS=218 applied, 0 pending`, `UNIT=active`, `LIVE_BUILD=0.1.0+98f64f3f`, build mode ended OFF.
- Canary validated at 1440 and 390: baseline 0, injected 1.10:1 failure detected, removed back to 0.
- Swept `/`, `/search?q=mystery`, one work page, `/arena` and `/library` at both widths: 0 overflow, 0 contrast failures, one `h1` per page, availability words on rendered work rows, reader-control opacity 0.62 at scroll 0 and 240.
- Deviations queued as UIR-7 (sub-44 standalone targets) and UIR-8 (SPA nav and server skip link).
- Dated JSON+PNG evidence: `docs/audits/uir6-2026-11-27/`.
- The app binary is the pre-docs-hash commit `98f64f3f`; this checkpoint adds only docs and evidence.

## 2026-11-27 — frontend parity UIR-7 checkpoint

- Added the UIR tap-target contract to `document.rs` (`SITE_NAV_CSS`), the search sort `<select>` and both SPA theme selects; added the `App.test.ts` assertion.
- Source probe: RED `failed=2`, GREEN `failed=0`; CSS mutant `min-width:1.75rem` went RED `failed=1` and was restored.
- `App.test.ts` on thinkcentre: `Test Files 1 passed (1)`, `Tests 16 passed (16)`, `VITEST_EXIT=0`; theme-class mutant gave `1 failed | 15 skipped`, `MUT_APP_EXIT=1`, restored.
- Baseline `scripts/gate.sh all` was killed as a confirmed `futex_do_wait` linker deadlock at load 70, not reported as a gate result.
- Canonical `cargo test -p darkhold-app --lib uir1_nav_tests` was SIGTERMed (`UIR7_RED_EXIT=143`) before test output on two attempts; no cargo GREEN is claimed. It will run together with UIR-8's Rust tests.
- New spec/plan: `docs/spec-amendments/frontend-score-parity-2026-11-27.md`, `docs/plans/frontend-score-parity-2026-11-27.md`.

## 2026-11-27 — frontend parity UIR-8 checkpoint

- Named both responsive SPA nav landmarks `Darkhold`; added a no-script skip link before the server nav and a real `<main>` around both work-page branches.
- Source probe: RED `failed=6`, GREEN `failed=0`; `href="#not-main"` mutant went RED `failed=1`; desktop-label mutant gave `expected 1 to be 2`; both restored.
- `App.test.ts` on thinkcentre: `Test Files 1 passed (1)`, `Tests 17 passed (17)`, `VITEST_EXIT=0`.
- Canonical Rust for both checkpoints: `uir1_nav_tests` `test result: ok. 3 passed; 0 failed`, `LIB_EXIT=0`; `work_page` `test result: ok. 7 passed; 0 failed`, `WORK_EXIT=0`.
- Canonical mutant for UIR-7: `2 passed; 1 failed`, `MUT_LIB_EXIT=101`; `min-width:2.75rem` restored byte-for-byte.

## 2026-11-28 — gate timing decision

Owner choice: finish UIR-9 first, then run the one full `scripts/gate.sh all` at the final frontend-parity checkpoint. The UIR-0..6 code, deploy and 1440/390 canary-valid DOM proof are complete, but no full-gate green was recorded for that series (the baseline run was killed as a linker deadlock). Do not run the gate now: the tree carries the uncommitted UIR-9 RED test and a cargo arm is live. Spec `docs/spec-amendments/frontend-score-parity-2026-11-27.md`, plans `docs/plans/ui-refactor-from-skeleton-2026-11-26.md` and `docs/plans/frontend-score-parity-2026-11-27.md`.

## 2026-11-28 — frontend parity UIR-9 checkpoint

- Hosted provenance now says `Readable here — this instance holds the text.`; the placeholder sentence is gone from the rendered work page.
- Absent facts collect into one exact `<dt>Facts not measured</dt>` row; raw repeated `<dd>unmeasured</dd>` cells are gone.
- Source probe: RED `failed=5`, GREEN `failed=0`. Canonical RED: `6 passed; 2 failed`, `RED_EXIT=101`.
- Canonical GREEN: `8 passed; 0 failed`, `GREEN_EXIT=0`; the first post-implementation run failed only because the plan's fact-order expectation was wrong, and the assertion was corrected to array order.
- Mutation 1: `7 passed; 1 failed`, `MUT1_EXIT=101`, restored. Weak mutation 2 passed (`8 passed`, `MUT2_EXIT=0`); it was rejected, the assertion tightened to `<dt>Facts not measured</dt>`, and rerun mutant gave `5 passed; 3 failed`, `MUT2_EXIT=101`, restored.
- Live grep deferred to the final deploy/re-score. Full gate remains deferred to the parity final by owner decision.

## 2026-11-28 — frontend parity UIR-10 checkpoint

- Added `ShortlistTray.svelte` and wired `/search` to the existing `want-to-read` work reading-status API; no new table, migration, endpoint or localStorage write.
- Four-work compare table shows author, words and availability from server result facts. Signed-out readers get the exact honest empty-state sentence.
- Owning Vitest files: RED `Failed to resolve import "./ShortlistTray.svelte"`, `RED_B_EXIT=1`; final GREEN `Test Files 2 passed (2)`, `Tests 33 passed (33)`, `GREEN_EXIT=0`.
- The first GREEN attempt had two test-side faults: a stale UIR-2 copy expectation (`Points elsewhere`) and a new test that shortlisted only one of two works. Both assertions were corrected, not the product.
- Mutation 1 (signed-out sentence): `1 failed`, `MUT1_EXIT=1`, restored. Mutation 2 (persisted status `reading`): `1 failed | 31 passed`, `MUT2_EXIT=1`, restored.
- A stalled Vitest arm was killed by exact PID after confirming its own esbuild service at `futex_do_wait`, 0.1% CPU; a known-good file then passed in 76s. XW-1 and the Polaris bar untouched.

## 2026-11-28 — frontend parity UIR-11 checkpoint

- Kept warning/availability/reading-status explicitly named as not applied; added a human source-day renderer at the document-search edge. No new filter joins, no stored-data or JSON API change.
- Canonical RED: `7 passed; 1 failed`, `RED_EXIT=101`. The clock test failed; the honesty test already passed.
- First GREEN attempt failed for a test fixture reason: the library_items row omitted `work_id`, so the search query printed `source unmeasured`. Fixture corrected; production unchanged.
- Final GREEN: `8 passed; 0 failed`, `GREEN_EXIT=0`, from durable log `target/uir11-green2.log` after an earlier `/tmp` log arm was lost across interruption.
- Two weak/invalid mutants were rejected: one reddened only on denied warnings, one clamped January and stayed green. Valid mutants reddened the clock assertion (`2 Feb 2026`) and the honesty assertion (`applied` instead of `not applied`), both `0 passed; 1 failed`, both restored.
- Final restored-tree GREEN: `8 passed; 0 failed`, `FINAL_EXIT=0`. Live acceptance is deferred to the final deploy/re-score.

## 2026-11-28 — frontend parity UIR-12 checkpoint

- Reading controls now say `Back to work` with the same `/works/{id}` href. Imported `Words:` lines use the server's readable-unit sum through the shared `grouped_count`; stored revisions unchanged.
- RED: unit `error[E0061]` (`RED_UNIT_EXIT=101`), integration `0 passed; 1 failed` (`RED_INT_EXIT=101`). GREEN: unit `5 passed`, integration `1 passed`.
- Mutant 1 (label reverted): `0 passed; 1 failed`, `MUT1_EXIT=101`, restored. Mutant 2 (`total + 1`): `4 passed; 1 failed`, `MUT2_EXIT=101`, restored.
- Final restored-tree GREEN: unit `5 passed`, `FINAL_UNIT_EXIT=0`; integration `1 passed`, `FINAL_INT_EXIT=0`. ADR 0033/0034 and XW-1 untouched.

## 2026-11-30 — frontend parity UIR-13 checkpoint

- The skip path is now real: work/search/landing/reader open `<main id="main">`; landing and reader emit `Skip to content`. Signed-out search adds a first-four table with title, author, words and source; it is not a ranking.
- RED: work/search/landing/reader each `0 passed; 1 failed`, exits `101`. GREEN: each `1 passed`, exits `0`. Mutants (skip target, heading, landing link) each `0 passed; 1 failed`, exits `101`, restored.
- Final restored tree: all four owning tests `1 passed`, exits `0`. ADR 0033/0034 and XW-1 untouched.
