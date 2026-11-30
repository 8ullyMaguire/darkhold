# Frontend score parity with the 2026-11-27 workspace sample

**Status:** accepted, execution in progress.
**Authority:** `docs/spec-amendments/ui-refactor-from-skeleton-2026-11-26.md`, ADR 0033, ADR 0034, ADR 0035.
**Evidence:** `/home/alvaro/darkhold-build-rescore-2026-11-27.md`, `/home/alvaro/darkhold-comparison-evidence-2026-11-27/rescore.json`.
**Authority for this turn:** the owner asked to “continue frontend refactor until reaching score parity with the new sample”.

## Problem

The fixed-rubric re-score of 2026-11-27 measured the deployed Darkhold build at **6.80/10** and the named workspace sample at **8.28/10**. The sample zip is pinned by SHA-256 `3144352126146812622770ccf883b5de35507691e92109ca8cdb6f4fcf1ca43d`. Deployed build was `0.1.0+98f64f3f`. Both canaries were valid (0 → 1.10:1 detected → 0), both had 0 document overflow and 0 contrast failures at 1440×1000 and 390×844.

The gap is not primarily taste. It is concentrated in decision support, wayfinding and honest states:

- deployed work page has no `<main>` landmark and still prints `The text is here.` twice;
- server-rendered documents have no skip link, and SPA surfaces carry no `nav[aria-label="Darkhold"]`;
- `Shelf` 37×44, `More` 40×44, `Sort` 88×19 and the anonymous theme selector 144×40 are standalone controls under 44px on at least one measured surface;
- warning, availability and reading-status fields are displayed but explicitly not applied in anonymous document search;
- no compare/shortlist set and no pairwise `NO VERDICT` surface exist in the product;
- reader has no product nav or back path, and the same work still reports `5,367` vs `6220` words.

The sample's own defects are not being copied: its `Operate` nav wraps alone at 390, its filter wall pushes results below the fold, and its sign-in, publishing, permissions, compare persistence and exports are mocks.

## Decision

Reach the sample's **weighted total** without adopting its stack or inventing its data. Keep Rust/Axum, Svelte, the document/SPA split, ADR 0033 and ADR 0034. Close the measured gaps in the product's own vocabulary, with targeted tests and live DOM proof. Where a sample behaviour depends on a parked experiment or mock persistence, implement the honest product behaviour and record why it scores equivalently or why the residual gap remains.

**No XW-1.** Reader-side ranking feedback, pairwise voting and a live `NO VERDICT` decision surface stay gated on the experiment loop. The injected Polaris bar and `estate/ui/src/chrome/topbar.js` stay untouched. A compare/shortlist set is allowed only when backed by a real product store and a signed-out honest empty state; no localStorage mock persistence ships.

## Goals and success criteria

1. Weighted re-score of deployed build is at least **8.28/10** on the same six-dimension rubric with the canary still valid.
2. Every standalone control measured on the matched surfaces has a hit box at least 44×44 at 390 and 1440.
3. Every measured surface has exactly one visible `nav[aria-label="Darkhold"]` with one current destination, and server documents have a working skip link to a real `<main>`.
4. Work pages contain no placeholder text and no raw `unmeasured` rows where a real fact is available; absent facts still use the accepted honest sentences.
5. Named search constraints either filter or are named as not applied; no field silently claims a constraint it does not enforce.
6. Each checkpoint has RED/GREEN output pasted into its card, one mutation that reddens the owning assertion, and state docs updated in the same commit.

## Non-goals

- No React/Vite migration, no component-library replacement, no route renaming.
- No copied fandom names, invented works, mock auth, mock publish/export or mock persistence.
- No changes to the scraper/import pipeline or historical metadata values.
- No reader palette/type-scale rewrite; ADR 0033 still separates archive chrome from reading room.
- No inline script in server-rendered documents; ADR 0034 still holds.
- No full workspace gate mid-checkpoint; run it once when the parity target is reached.

## Constraints

- Frontend builds: `node node_modules/vite/bin/vite.js build`, never `pnpm build`.
- Release builds happen on thinkcentre through `~/.local/bin/estate-build-mode.sh`, with the documented LTO/codegen/target variables.
- The shipped binary must be re-deployed before a live re-score; source-only changes do not count.
- Re-score must pin the sample zip hash and report build hash, canary, scores and evidence path.

## Acceptance evidence

| id | requirement | command or observation |
| --- | --- | --- |
| UIR-7 | standalone targets are at least 44×44 | Rust CSS-contract test green; mutation red; live probe reports 0 sub-44 standalone targets on matched surfaces |
| UIR-8 | one visible Darkhold nav, one active state, server skip link to a real main | `cargo test -p darkhold-app --lib uir1_nav_tests` and `node node_modules/vitest/vitest.mjs run src/App.test.ts` green; live probe reports visible nav count 1 per viewport |
| UIR-9 | no placeholder text or raw sentinel rows on work pages | targeted work-page test and live DOM grep prove `The text is here.` absent and accepted copy present |
| UIR-10 | real shortlist/compare set with honest empty state | targeted store/component test; no localStorage-backed persistence |
| UIR-11 | named constraints filter or are named as unapplied | targeted search test; live URL proof |
| UIR-12 | reader has a back path and one word count per work | targeted reader/work test; live DOM proof |
| Final | weighted score parity | re-score JSON with deployed build ≥ 8.28, canary VALID, 0 overflow |

## Refusals and rejected alternatives

- **Enable XW-1 to gain decision-support points.** Rejected: the owner previously froze it and the experiment loop has no data; a decorative vote surface would be a lie.
- **Port the sample's React/Vite stack.** Rejected: ADR 0035 and the measured scores reward patterns, not stack.
- **Copy the sample's mock state into localStorage.** Rejected: it would make compare/persistence appear to work while surviving nothing.
- **Relax the rubric or ignore the canary.** Rejected: the score only means something if the same instrument is used both times.

## UIR-9 amendment — honest work-page copy (2026-11-28)

The rescore found two rendered `The text is here.` strings and repeated raw `unmeasured` cells on the public work page. The clone's earlier report also flagged raw ISO timestamps; those live on the document search page, so timestamp humanising is carried into UIR-11 (the search card) rather than smuggled into the work-page card. This amendment adds that scope decision without changing the accepted score target.

Accepted copy decisions:

- `Provenance::Hosted` renders `Readable here — this instance holds the text.` — the same availability vocabulary as `WorkCard`, never the placeholder sentence.
- The dossier lists measured facts as real values and collects every absent fact into one row named `Facts not measured`. A reader never sees five identical fake values.
- `unmeasured` remains allowed in prose that explicitly names an unknown, but not as a repeated `<dd>` value.
- No new data source, no inferred taste claim, no ADR 0033/0034 change, and no touch to XW-1 or the Polaris bar.

Acceptance is a targeted `work_page` test, canonical RED/GREEN plus a mutation that restores the placeholder, and a live grep after the final deploy.

## UIR-10 amendment — compare/shortlist set (2026-11-28)

The re-score found no real compare/shortlist set. Decision: reuse the existing server-backed `want-to-read` reading status on `/works/{id}/reading-status` as the shortlist. It is already per-account, persisted, and keyed by work id; no new table, migration or endpoint is needed. In the UI the control says **Shortlist** / **On shortlist**, and the tray says what the store means.

Constraints carried into the card:

- Signed-in readers can shortlist at most four works from the current result set; removal writes `DELETE /works/{id}/reading-status`.
- The compare table shows author, words and availability from facts already on the result row. It never invents a ranking, a pairwise vote or `NO VERDICT` (XW-1 stays parked).
- Signed-out readers see `Sign in to keep a shortlist. Nothing is saved on this device.` No localStorage is read or written.
- The tray is a pure Svelte component; the owning tests are Vitest files only. No Rust route changes.

## UIR-11 amendment — constrained search and honest clocks (2026-11-28)

The document search already names warning, availability and reading-status as not applied. Turning those three into filters would require new joins across both SQLite and PostgreSQL and a change to `SearchFilters`; that is a data-model change, not a copy fix, and the re-score gap is better closed by making the existing honesty and recovery legible. Decision: keep the explicit not-applied sentence and add an owning test that fails if it disappears. Also humanise the raw source clock: `2026-01-02T03:04:05Z` renders as `updated 2 Jan 2026`, with an unreadable clock named as such rather than echoed as an ISO blob.

Constraints carried into the card:

- No new filter is silently claimed. The not-applied sentence must name `warning`, `availability` and `reading_status`.
- Humanising is presentation only. The stored value and the JSON API are unchanged.
- A malformed clock gets an honest sentence, not a panic or a fabricated date.
- The work-page copy stays as UIR-9 shipped it; no timestamp logic is duplicated there.

## UIR-12 amendment — reader wayfinding and one word count (2026-11-28)

The sample reader makes the way back explicit; Darkhold currently has the work-title link in the bar and a `Work` link in Reading controls, but the re-score found no named back path. The same re-score found the work page reporting `5,367` words while an imported reader body printed `Words: 6220`. Decision: keep the Reading Room free of site chrome (ADR 0033/0034), change the existing control to say **Back to work**, and replace an imported `Words:` line with the server's own sum of readable units, formatted through the same `grouped_count` helper the work page uses.

Constraints carried into the card:

- No site nav, points, badges or suggestion rail enters the reader.
- The back link keeps its existing `/works/{work_id}` href; only its label becomes explicit.
- The stored revision stays untouched; the correction is made at render time, at the same edge where sanitising already happens.
- No raw source count is shown when a server projection exists; when no readable unit has a count, the imported line stays named rather than being guessed.

## UIR-13 amendment — a real skip path and a first-four comparison (2026-11-30)

The live DOM audit found the skip path broken where it existed: `work_page`, `search_page`, `landing_page` and `reader_page` open `<main>` without `id="main"`, while document pages emit `href="#main"`. Landing and reader have no skip link at all. The same audit found the signed-out search page has no comparison surface: a reader with 19 hits must scan prose rows one at a time.

Decision: make the skip target real on every server-rendered page that already owns a skip link, add the same skip link to the landing and reader surfaces, and add a server-rendered **first four results** table to the signed-out search document. The table is not a user-selected shortlist and not a ranking: its caption says it is the first four results in the current order, and its columns are title, author, words and source. The signed-in SPA keeps the account-backed shortlist/compare tray from UIR-10.

Constraints carried into the card:

- No new store, migration, API field or query language. The table renders fields already on `SearchResult`.
- The table appears only when the result set has at least two hits and never shows more than four.
- The skip link must target an element that exists; a string-only assertion is not enough.
- ADR 0033/0034 stays intact: no site nav enters the reader; the reader gets only the skip path and its existing back path.
- XW-1 and the injected Polaris bar stay untouched.

## Ordering

UIR-7 then UIR-8 first: they are already queued deviations from UIR-6 and are cheap, measurable and shared by many surfaces. UIR-9 removes hard-copy failures. UIR-10/UIR-11 address the largest weight (decision support and interaction). UIR-12 closes the reading-room wayfinding gap. Re-score only after a fresh deploy of the final code hash.
