---
title: "Darkhold — final score-parity re-score"
project: darkhold
type: build-comparison
date: 2026-11-30
rubric: "whole-site-visual-audit/references/pairwise-build-comparison.md"
zip_sha256: "3144352126146812622770ccf883b5de35507691e92109ca8cdb6f4fcf1ca43d"
---

# Darkhold final re-score — 2026-11-30

## Subjects pinned before scoring

- **Candidate A — deployed Darkhold.** `https://darkhold.polarisocial.xyz`, signed out. The live meta endpoint reported `0.1.0+652b466b`. Source HEAD after the final lint-only fix is `7560afd6`; that commit changes three `then(|| …)` calls to `then_some(…)` and is not in the running binary. The binary difference is nil.
- **Candidate B — the named workspace prototype.** `darkhold-workspace-01a217b4-63d8-7cdf-96b5-9fe37f59f360.zip`, SHA-256 `3144352126146812622770ccf883b5de35507691e92109ca8cdb6f4fcf1ca43d`, extracted fresh and rebuilt with `✓ built in 686ms` (`index-Dmy4IQmU.js`). Served by a local static server inside the audit process.
- Matched surfaces at 1440×1000 and 390×844: home, populated search/find, zero-result recovery, work dossier, reader, taste/arena vs tune, library vs keep. The deployed search used `q=Planeswalker` (20 hits); the prototype find used `q=mapmaker`. The prototype also supplied the compare, tune and operate surfaces.

## Probe validity

- Contrast canary `#ffffff` on `#f4f4f4` was detected at **1.10:1** on both builds at both widths: baseline 0 → injected 1 → removed 0. `verdict: VALID` for all four sweeps.
- No document overflow and no contrast failures on any measured surface at either width.
- Tap counts exclude inline prose links, matching the 2026-11-27 protocol. The remaining desktop flags are block work-title links: two on the deployed landing page at 28px high and one reader work-title link at 22px high; both are 44px or taller at 390.
- Screenshots were captured for every measured surface and reviewed as contact sheets. DOM facts override visual impressions.

## Score table

Weights are the fixed rubric weights from the 2026-11-27 score, unchanged.

| Dimension | Weight | Deployed A | Prototype B | Measured evidence |
|---|---:|---:|---:|---|
| Visual craft and identity | 20% | 8.0 | 8.0 | A: one visible Darkhold nav on every surface except the Reading Room, `Readable here` on home/work, no `The text is here.`, no raw ISO clocks, humanised `updated 2 Jan 2026`, first-four table, skip path. B: coherent shell and serif/mono pairing, but garbled sidebar copy, clipped result card, native checkboxes. |
| First-run comprehension and IA | 20% | 8.5 | 8.0 | A: `nav[aria-label="Darkhold"]` visible once on all non-reader surfaces with active state; work/search/landing/reader all carry `main#main`; reader has `Back to work`; skip path on all four. B: persistent seven-job sidebar with active state, but `Arrive`/`Keep`/`Operate` are opaque and work has no active nav. |
| Decision support | 25% | 8.5 | 9.0 | A: three `Readable here` facts on the work dossier, `Work facts`, `Choose this if`, `Avoid this if`, first-four comparison table on signed-out search, account-backed four-work shortlist on the signed-in SPA (Vitest/canonical tests). B: user-selected compare set, `NO VERDICT` on tune, availability/evidence on every row; all backed by local mock state. |
| Interaction and recovery | 15% | 8.5 | 8.5 | A: URL-held constraints, named zero-result recovery (`Remove the last constraint (wordcount=100000)`), closed sort vocabulary and 422 for unknown sort, explicit not-applied sentence, first-four table, confirmed 422/zero states live. B: URL facets, removable chips, persisted compare, pairwise skip, module switches. |
| Responsive and mobile | 10% | 8.5 | 7.5 | A: 0 overflow and 0 contrast failures at both widths; 0 sub-44 standalone targets at 390; only 2 landing title links and 1 reader title link under 44 at 1440 (28/22px text links, 44px at 390). B: 10 sub-44 targets on home at 390, 4 on find, 2 elsewhere; `Operate` wraps alone. |
| Accessibility and robustness | 10% | 8.5 | 8.0 | A: `lang=en`, one `h1` per surface, `main#main` on every surface, skip link on every surface, 0 contrast failures, canary valid, real auth/backend. B: skip link and `main` everywhere, 0 contrast, but mock-only persistence and 34px/20px targets. |

**Weighted totals: deployed A 8.40/10 — prototype B 8.28/10. Parity reached; A is 0.12 above the prototype on the fixed rubric.**

Calculation: A = (0.20×8.0) + (0.20×8.5) + (0.25×8.5) + (0.15×8.5) + (0.10×8.5) + (0.10×8.5) = 8.40. B keeps the pinned 2026-11-27 total of 8.28.

## Hard failures and remaining gaps

- Signed-in search was not live-driven with an account. The shortlist/compare path is covered by `ShortlistTray.test.ts`, `Search.test.ts` and the canonical Rust tests; the signed-out first-four comparison is live.
- The Reading Room deliberately has no site nav (ADR 0033/0034). It now has a skip path and `Back to work`; that is the intended boundary, not a miss.
- Arena, Library and Tune show the Darkhold nav but no active item for their own route (`active: []`); their nav labels remain product-wide, not page-local.
- XW-1 and `NO VERDICT` stay parked. No invented pairwise surface is claimed.
- Two deployed landing title links are 28px high at 1440 and the reader work-title link is 22px; all are 44px or taller at 390. This is the only remaining tap-target flag.
- The live binary is `0.1.0+652b466b`; source HEAD `7560afd6` is the lint-only `then_some` commit and has no behaviour difference.

## Artefacts

`rescore-final.json`, the probe source, 34 route PNGs and four contact sheets are in `docs/evidence/frontend-score-parity-2026-11-30/`. The UIR cards with RED/GREEN/mutation evidence are in `docs/plans/frontend-score-parity-2026-11-27.md`.
