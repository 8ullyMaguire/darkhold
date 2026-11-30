# Frontend score parity — execution cards

**Spec:** `docs/spec-amendments/frontend-score-parity-2026-11-27.md`
**Baseline:** `/home/alvaro/darkhold-build-rescore-2026-11-27.md` (deployed 6.80, sample 8.28).
**Instrument:** `/home/alvaro/darkhold-comparison-evidence-2026-11-27/probe-rescore.js.txt`.
**Conventions:** run the owning test file plus the card's acceptance command only. Paste real RED/GREEN/mutation output into the card before closing it. Full gate once at the end. Never touch XW-1 or the injected Polaris bar.

## Ordering constraints

UIR-7 before UIR-8: both are already queued UIR-6 deviations, and tap-target CSS is independent of nav markup. UIR-8 before UIR-9 because the work-page `<main>` wrapper lands in the same file as the placeholder work. UIR-9 before UIR-10/11 because hard copy failures outrank new decision surfaces. UIR-12 last because reader changes need a fresh deploy for meaningful DOM proof. Detailed code is written immediately before each card is started; distant cards carry ordering only.

---

## UIR-7 — every standalone control has a 44×44 hit box

### Files

- `crates/app/src/routes/document.rs` — `SITE_NAV_CSS` (lines 29–38).
- `crates/app/src/routes/search_page.rs` — the `<select name="sort">` attributes (line 219).
- `frontend/src/app.css` — `.site-header select` block (line 49).
- `crates/app/src/routes/document.rs` — inline `mod uir1_nav_tests`.
- `crates/app/tests/search_page.rs` — existing sort assertions.
- `frontend/src/App.test.ts` — anonymous theme-control test.

### Step 1 — RED: server nav hit-box contract

Add to `mod uir1_nav_tests` in `crates/app/src/routes/document.rs`:

```rust
#[test]
fn site_nav_links_have_square_hit_boxes() {
    let html = site_nav_html(Some("/"));
    assert!(
        html.contains("min-width:2.75rem"),
        "every standalone nav link needs a square hit box: {html}"
    );
    assert!(html.contains("min-height:44px"), "{html}");
}
```

`site_nav_html` returns the emitted nav plus its CSS in this checkout; if it returns only markup, assert against `SITE_NAV_CSS` instead and name that in the card. Expected RED before the CSS edit:

```sh
cd /home/alvaro/code/rust/darkhold
cargo test -p darkhold-app --lib uir1_nav_tests
```

Expected output contains `test site_nav_links_have_square_hit_boxes ... FAILED`, `test result: FAILED. 3 passed; 1 failed`, exit 101. Paste the real lines into this card.

### Step 2 — GREEN: CSS and markup

In `SITE_NAV_CSS`, change the anchor rule to include centring and a minimum width:

```css
nav.site-nav a{display:inline-flex;align-items:center;justify-content:center;min-height:44px;min-width:2.75rem;color:var(--text-link,inherit);text-decoration:none}
```

Add the sort-control contract to the same string:

```css
.doc .sort-control{min-height:44px;padding:0 var(--space-2)}
```

At `crates/app/src/routes/search_page.rs:219`, add the class without changing the name or aria-label:

```rust
page.open(
    "select",
    &[
        ("name", "sort"),
        ("aria-label", "Sort"),
        ("class", "sort-control"),
    ],
);
```

In `frontend/src/app.css`, extend the existing standalone-control block with selectors for both theme selects:

```css
.site-header select,
#theme-select,
#theme-select-anon {
  min-height: 2.75rem;
}
```

If the global block already applies, still add the two id selectors explicitly: they are the measured 144×40 targets.

Expected GREEN:

```sh
cargo test -p darkhold-app --lib uir1_nav_tests
cargo test -p darkhold-app --test search_page
```

Expected: `test result: ok. 4 passed` for the inline module and `test result: ok. 6 passed` for `search_page`.

### Step 3 — SPA theme target test

In `frontend/src/App.test.ts`, add one assertion to the existing anonymous-shell test:

```ts
for (const id of ['theme-select-anon']) {
  expect(document.getElementById(id)?.classList.contains('theme-control')).toBe(true);
}
```

Before adding the class in `App.svelte` this test fails. Add `class="theme-control"` to the anonymous `<select>` at `App.svelte:537` and to the signed-in `<select>` at `App.svelte:513`. Add `#theme-select,#theme-select-anon,.theme-control{min-height:2.75rem}` to `frontend/src/app.css`.

Expected:

```sh
cd /home/alvaro/code/rust/darkhold/frontend
node node_modules/vitest/vitest.mjs run src/App.test.ts
```

Expected: `Test Files 1 passed (1)`, `Tests N passed`, `0 failed`; paste the real count.

### Step 4 — mutation proof

Change `min-width:2.75rem` to `min-width:1.75rem` in `SITE_NAV_CSS`, run the inline test, require `site_nav_links_have_square_hit_boxes ... FAILED` and exit 101, then restore byte-for-byte. Do not re-run GREEN if restoration is byte-identical. Repeat with the `sort-control` class removed for the `search_page` test if time permits; record whichever mutant was actually run.

### Step 5 — live acceptance

After deploy, run the pinned probe at 390 and 1440 and require 0 standalone controls below 44px on `/`, `/search`, one work page, `/arena`, `/library`. The probe must exclude inline prose links and validate the 1.10:1 canary before trusting the zero.

### Status

Implemented; source-contract and SPA tests green, mutations red. Canonical `cargo test` is still pending because two attempts under load 54–70 were SIGTERMed before linking the 189 MB lib-test binary; it will run once with UIR-8's Rust tests.

Execution evidence (2026-11-27):

```
# RED — source contract before the CSS edit:
FAIL: centred standalone labels -> justify-content:center
FAIL: square 44px hit box -> min-width:2.75rem
PASS: 44px minimum height -> min-height:44px
UIR7_CSS_CONTRACT_RED; failed=2
UIR7_PROBE_EXIT=1

# GREEN — after the CSS edit:
PASS: centred standalone labels -> justify-content:center
PASS: square 44px hit box -> min-width:2.75rem
PASS: 44px minimum height -> min-height:44px
UIR7_CSS_CONTRACT_GREEN; failed=0
UIR7_PROBE_EXIT=0

# SPA test, run on thinkcentre (sshfs-linked node_modules is incomplete):
✓ src/App.test.ts (16 tests) 1686ms
Test Files  1 passed (1)
     Tests  16 passed (16)
VITEST_EXIT=0

# Mutation 1 — min-width:2.75rem -> 1.75rem:
FAIL: square 44px hit box -> min-width:2.75rem
UIR7_CSS_CONTRACT_RED; failed=1
MUT_CSS_EXIT=1
# Restored byte-for-byte.

# Mutation 2 — class removed from #theme-select-anon:
× application shell > gives the anonymous theme selector a standalone hit-box class
  → expected false to be true
Tests  1 failed | 15 skipped (16)
MUT_APP_EXIT=1
# Restored byte-for-byte.

# Canonical Rust (after combined UIR-7/UIR-8 edits, before mutant):
test routes::document::uir1_nav_tests::site_nav_links_have_square_hit_boxes ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 306 filtered out; finished in 2.13s
LIB_EXIT=0

# Canonical mutant — min-width:2.75rem -> 1.75rem:
test routes::document::uir1_nav_tests::site_nav_links_have_square_hit_boxes FAILED
test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 306 filtered out; finished in 2.34s
MUT_LIB_EXIT=101
# Restored byte-for-byte; GREEN above applies to the restored file.
```

The probe file is scratch-only (`~/.hermes/profiles/coding/cache/scratch/dh-rescore-2026-11-27/uir7_css_probe.py`); the committed Rust test asserts the same contract and is green above. The earlier SIGTERMed attempts (`UIR7_RED_EXIT=143`) are not used as evidence.

---

## UIR-8 — one visible Darkhold nav, skip link and real main landmark

### Files

- `crates/app/src/routes/document.rs` — `SITE_NAV_CSS`, `shell_active`, `emit_site_nav`, inline tests.
- `crates/app/src/routes/work_page.rs` — `document()` at line 137 and `withheld()` at line 490.
- `crates/app/tests/work_page.rs` — target test file.
- `frontend/src/App.svelte` — `nav.desktop` at line 420 and `nav.mobile` at line 551.
- `frontend/src/App.test.ts` — shell nav test.

### Step 1 — RED: server skip-link and main landmark

Use the existing public-work fixture in `crates/app/tests/work_page.rs`. Add a test named `a_server_document_has_a_skip_link_to_a_real_main` that fetches the fixture route and asserts on its body:

```rust
assert!(body.contains("class=\"skip-link\""), "skip link missing: {body}");
assert!(body.contains("href=\"#main\""), "skip target missing: {body}");
assert!(body.contains("<main"), "main landmark missing: {body}");
```

Read the file's existing helper before writing the assertion: use the same fixture and body variable the neighbouring public-work test uses, not a newly invented helper.

Expected RED:

```sh
cargo test -p darkhold-app --test work_page
```

Expected: the new assertion fails with `the skip target must exist` or equivalent, `test result: FAILED`, exit 101.

### Step 2 — GREEN: server shell

In `SITE_NAV_CSS`, add a no-script skip link style:

```css
nav.site-nav+.skip-link,
.doc>a.skip-link{position:absolute;left:var(--space-3,1rem);top:-4rem;z-index:20;padding:.5rem .75rem;background:var(--color-bg,white);color:var(--text-primary,inherit)}
.doc>a.skip-link:focus{top:var(--space-2,.5rem)}
```

In `shell_active`, after `page.open("body", ...)` and before `emit_site_nav`, emit:

```rust
page.open("a", &[("class", "skip-link"), ("href", "#main")])
    .text("Skip to content")
    .close("a");
```

In `crates/app/src/routes/work_page.rs`, wrap both the public `document()` body and the `withheld()` body in a real main landmark:

```rust
page.open("main", &[]);
page.open("article", &[("class", "work")]);
// ... existing content ...
page.close("article");
page.close("main");
page.close("body");
```

Apply this at the two existing `page.open("article", &[("class", "work")])` sites (lines 184 and 500) and their matching `page.close("article")` sites (lines 483 and 519). Do not duplicate the `<main>` inside `not_found()`; it already opens one.

Expected GREEN:

```sh
cargo test -p darkhold-app --test work_page
cargo test -p darkhold-app --lib uir1_nav_tests
```

Expected: `work_page 6 passed` (or 7 if a new test was added) and `uir1_nav_tests` green.

### Step 3 — GREEN: SPA nav landmarks

At `frontend/src/App.svelte:420` and `:551`, change `aria-label="Main"` to `aria-label="Darkhold"`. Keep the `desktop` and `mobile` classes: CSS already hides one at each viewport, so there is one **visible** Darkhold nav. Do not add a third nav and do not touch the injected `<polaris-chrome>`.

In `frontend/src/App.test.ts`, add:

```ts
expect(document.querySelectorAll('nav[aria-label="Darkhold"]').length).toBe(2);
expect(document.querySelectorAll('nav[aria-label="Main"]').length).toBe(0);
```

Expected RED before the markup change: the first expectation is 0. Expected GREEN after: both pass.

```sh
node node_modules/vitest/vitest.mjs run src/App.test.ts
```

Expected: file green with 0 failed; paste real count into the card.

### Step 4 — mutation proof

Mutate the server skip link `href="#main"` to `href="#not-main"`, run `cargo test -p darkhold-app --test work_page`, require the skip-target assertion to fail, restore. Mutate one SPA `aria-label="Darkhold"` back to `"Main"`, run `App.test.ts`, require failure, restore. Paste both outputs.

### Step 5 — live acceptance

After deploy, run the pinned probe at 390 and 1440. Report **visible** Darkhold nav count using `getClientRects().length`, not raw DOM count, and require 1 visible nav and exactly 1 `aria-current="page"` per viewport. Require 0 contrast failures and a valid canary. Record `/arena`, `/library`, reader and the three server surfaces separately.

### Status

Implemented; source-contract and SPA tests green, mutations red. Canonical Rust tests are running in the same checkpoint as UIR-7.

Execution evidence (2026-11-27):

```
# RED — source contract before edits:
FAIL: server shell emits skip link
FAIL: server shell styles skip link
FAIL: public work has main landmark
FAIL: desktop nav is Darkhold
FAIL: mobile nav is Darkhold
FAIL: no Main-labelled shell nav
UIR8_CONTRACT_RED; failed=6
UIR8_PROBE_EXIT=1

# GREEN — after edits:
PASS: server shell emits skip link
PASS: server shell styles skip link
PASS: public work has main landmark
PASS: desktop nav is Darkhold
PASS: mobile nav is Darkhold
PASS: no Main-labelled shell nav
UIR8_CONTRACT_GREEN; failed=0
UIR8_PROBE_EXIT=0

# SPA test on thinkcentre:
✓ src/App.test.ts (17 tests) 2076ms
Test Files  1 passed (1)
     Tests  17 passed (17)
VITEST_EXIT=0

# Mutation 1 — href="#main" -> "#not-main":
FAIL: server shell emits skip link
UIR8_CONTRACT_RED; failed=1
MUT_UIR8_EXIT=1
# Restored byte-for-byte.

# Mutation 2 — desktop nav label -> "Main":
× application shell > names both responsive shell navs as Darkhold
  → expected 1 to be 2
Tests  1 failed | 16 skipped (17)
MUT_NAV_EXIT=1
# Restored byte-for-byte.

# Canonical Rust:
test a_server_document_has_a_skip_link_to_a_real_main ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 48.95s
WORK_EXIT=0
```

The two responsive SPA nav landmarks are both named Darkhold; CSS hides one per viewport, so the live probe counts **visible** navs rather than raw DOM nodes.

---

## UIR-9 — honest work-page copy

### Files

- `crates/app/src/routes/work_page.rs` — the `sentence` match at lines 248–253 and the dossier `facts` array at lines 304–324.
- `crates/app/tests/work_page.rs` — the public-work test's label list at lines 224–236 and the new regression test below it.

### Step 1 — RED: one failing test for both copy failures

In `crates/app/tests/work_page.rs`, remove `"unmeasured"` from the label loop in `a_public_work_renders_as_a_readable_document` and add `"Facts not measured"`. Then append:

```rust
#[tokio::test]
async fn a_work_page_names_absent_facts_once_and_uses_a_real_provenance_sentence() {
    let harness = Harness::new("honest-copy").await;
    harness.seed().await;
    let mut client = harness.client();

    let (status, body) = client.get(&format!("/works/{PUBLIC_WORK}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        !body.contains("The text is here."),
        "the hosted sentence must state a fact, not a placeholder: {body}"
    );
    assert!(
        body.contains("Readable here — this instance holds the text."),
        "hosted provenance must use the product's availability words: {body}"
    );
    assert_eq!(
        body.matches(">unmeasured<").count(),
        0,
        "absent facts must be collected into one named line, not fake values: {body}"
    );
    assert!(
        body.contains("Facts not measured"),
        "one named row must own the absent facts: {body}"
    );
    assert!(
        body.contains("source, last source update, warnings, characters, relationships not measured here."),
        "every absent fixture fact must be named once: {body}"
    );
}
```

Run only:

```sh
cd /personal/documents/code/rust/darkhold
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test work_page
```

Expected RED: `test a_work_page_names_absent_facts_once_and_uses_a_real_provenance_sentence ... FAILED`, one failed/6 passed, exit 101. The old public-work test also fails on the missing `Facts not measured` label. Paste the real lines here before coding.

### Step 2 — GREEN: real sentence and one missing-facts row

In `work_page.rs`, replace only the hosted arm:

```rust
Provenance::Hosted => "Readable here — this instance holds the text.",
```

Replace the fixed `facts: [(&str, &str); 11]` and its render loop with measured/missing collection:

```rust
    let facts: [(&str, Option<String>); 11] = [
        ("Source", None),
        ("Last source update", None),
        ("Words", Some(length_words)),
        ("Parts", Some(parts_words)),
        ("Completion", Some(completion)),
        ("Rating", Some(rating)),
        ("Warnings", (!warnings.is_empty()).then(|| warning_words)),
        ("Relationships", (!relationships.is_empty()).then(|| relationship_words)),
        ("Characters", (!characters.is_empty()).then(|| character_words)),
        ("Availability", Some(availability.to_string())),
        ("Evidence", Some(sentence.to_string())),
    ];
    let mut measured: Vec<(&str, String)> = Vec::new();
    let mut missing: Vec<&str> = Vec::new();
    for (label, value) in facts {
        match value {
            Some(value) => measured.push((label, value)),
            None => missing.push(label),
        }
    }
    if !missing.is_empty() {
        let listed = missing
            .iter()
            .map(|label| label.to_lowercase())
            .collect::<Vec<_>>()
            .join(", ");
        measured.push(("Facts not measured", format!("{listed} not measured here.")));
    }
    for (label, value) in measured {
        page.open("dt", &[]).text(label).close("dt");
        page.open("dd", &[]).text(&value).close("dd");
    }
```

Do not change `Biggest unknown`; its explicit sentence is already honest and the test for it stays. Do not add scripts, localStorage or a new endpoint.

Expected GREEN:

```sh
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test work_page
```

Expected: `test result: ok. 7 passed; 0 failed`, exit 0. Paste the real line here.

### Step 3 — mutation proof

Run two mutations separately; restore each before the next:

1. `Readable here — this instance holds the text.` → `The text is here.` must fail the provenance assertion.
2. `measured.push(("Facts not measured", ...))` → `measured.push(("Facts not measuredx", ...))` must fail the label assertion in both tests.

Use the same command as Step 2. Paste the real failure counts and exit codes; do not claim a mutation that was not run.

### Step 4 — live acceptance

After the final deploy only: `curl -s https://darkhold.polarisocial.xyz/works/<public-id> | grep -c 'The text is here\.'` must print 0; `grep -c 'Facts not measured'` must print 1. This is part of the final re-score, not a mid-checkpoint deploy.

### Status

Closed 2026-11-28. Implementation and evidence below; first mutation that did not redden is recorded rather than hidden.

```text
# Canonical RED — before implementation:
test a_work_page_names_absent_facts_once_and_uses_a_real_provenance_sentence ... FAILED
test a_public_work_renders_as_a_readable_document ... FAILED
test result: FAILED. 6 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 86.61s
RED_EXIT=101

# Source probe RED before implementation:
FAIL: no placeholder sentence
FAIL: hosted sentence carries availability
FAIL: missing facts use one row
FAIL: no raw Source unmeasured cell
FAIL: no raw Last source update cell
UIR9_COPY_RED; failed=5
UIR9_PROBE_EXIT=1

# Source probe after implementation:
PASS: no placeholder sentence
PASS: hosted sentence carries availability
PASS: missing facts use one row
PASS: no raw Source unmeasured cell
PASS: no raw Last source update cell
UIR9_COPY_GREEN; failed=0
UIR9_PROBE_EXIT=0

# First canonical attempt after implementation:
test result: FAILED. 7 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 79.91s
GREEN_EXIT=101
# Cause: plan's expected fact order was wrong. The code emits array order
# "warnings, relationships, characters"; the assertion expected "warnings, characters, relationships".
# Assertion corrected to the real order; production code unchanged.

# Canonical GREEN:
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 55.73s
GREEN_EXIT=0

# Mutation 1 — hosted sentence -> "The text is here.":
test result: FAILED. 7 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 94.78s
MUT1_EXIT=101
# Restored byte-for-byte.

# Weak mutation 2 — "Facts not measured" -> "Facts not measuredx":
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 28.42s
MUT2_EXIT=0
# Not accepted as evidence: body.contains("Facts not measured") matched the prefix.
# Assertion tightened to body.contains("<dt>Facts not measured</dt>"); code restored.

# Canonical GREEN with tightened assertion:
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 55.73s
GREEN_EXIT=0

# Mutation 2 rerun with tightened assertion:
test result: FAILED. 5 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 324.03s
MUT2_EXIT=101
# Restored byte-for-byte; GREEN above applies to the restored file.
```

Live grep is deferred to the final deploy and re-score, as Step 4 says.

---

## UIR-10 — server-backed shortlist and compare set

### Files

- `frontend/src/lib/components/ShortlistTray.svelte` — new pure component.
- `frontend/src/lib/components/ShortlistTray.test.ts` — new owning test.
- `frontend/src/lib/components/WorkRow.svelte` — optional `shortlisted`, `signedIn`, `onshortlist` props.
- `frontend/src/routes/Search.svelte` — reads/writes `want-to-read` through the existing API and renders the tray.
- `frontend/src/routes/Search.test.ts` — extend existing API mock with the three reading-status functions.

### Step 1 — RED: component and page tests

Add to `Search.test.ts`:

```ts
const fetchWorkReadingStatus = vi.fn();
const setWorkReadingStatus = vi.fn();
const clearWorkReadingStatus = vi.fn();

vi.mock('../lib/api', () => ({
  searchWorks: (...args: unknown[]) => searchWorks(...args),
  fetchSearchHistory: (...args: unknown[]) => fetchSearchHistory(...args),
  clearSearchHistory: (...args: unknown[]) => clearSearchHistory(...args),
  fetchWordHistogram: (...args: unknown[]) => fetchWordHistogram(...args),
  ApiError: class ApiError extends Error { isAuthRequired = false; },
  createCatalogueView: (...args: unknown[]) => createCatalogueView(...args),
  createSearchAlert: (...args: unknown[]) => createSearchAlert(...args),
  fetchWorkReadingStatus: (...args: unknown[]) => fetchWorkReadingStatus(...args),
  setWorkReadingStatus: (...args: unknown[]) => setWorkReadingStatus(...args),
  clearWorkReadingStatus: (...args: unknown[]) => clearWorkReadingStatus(...args),
}));
```

Reset the three mocks in `beforeEach`: status resolves `null`; set resolves `{ status: 'want-to-read', started_at: null, finished_at: null, updated_at: '2026-11-28T00:00:00Z', version: 1 }`; clear resolves `undefined`. Add:

```ts
it('shortlists a result through the work status API and compares it', async () => {
  searchWorks.mockResolvedValue({
    items: [
      {
        work_id: 'work-1', title: 'Short Work', author_handle: 'alpha',
        word_count: 1200, score: 7, provenance: 'hosted', status: 'live',
      },
      {
        work_id: 'work-2', title: 'Long Work', author_handle: 'beta',
        word_count: 6200, score: 8, provenance: 'referenced', status: 'live',
      },
    ],
  });
  fetchWorkReadingStatus.mockResolvedValue(null);

  render(Search);
  await fireEvent.input(screen.getByLabelText('Search query'), { target: { value: 'winter' } });
  await fireEvent.click(screen.getByText('Search'));

  await fireEvent.click(await screen.findByRole('button', { name: 'Add Short Work to shortlist' }));
  expect(setWorkReadingStatus).toHaveBeenCalledWith('work-1', 'want-to-read');

  const table = await screen.findByRole('table', { name: 'Compare shortlisted works' });
  expect(table.textContent).toContain('Short Work');
  expect(table.textContent).toContain('1,200');
  expect(table.textContent).toContain('Reference only · text not held');
});
```

Create `ShortlistTray.test.ts` with a signed-out case:

```ts
import { render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import ShortlistTray from './ShortlistTray.svelte';

describe('ShortlistTray', () => {
  it('explains the signed-out empty state without touching localStorage', () => {
    const setItem = vi.spyOn(Storage.prototype, 'setItem');
    render(ShortlistTray, { props: { works: [], signedIn: false } });
    expect(screen.getByText(/Sign in to keep a shortlist\. Nothing is saved on this device\./)).toBeTruthy();
    expect(setItem).not.toHaveBeenCalled();
    setItem.mockRestore();
  });
});
```

Expected RED: `ShortlistTray.svelte` cannot be resolved and the Search page has no shortlist button. Paste the real Vitest lines before implementing.

Run only:

```sh
ssh thinkcentre 'cd /personal/documents/code/rust/darkhold/frontend && node node_modules/vitest/vitest.mjs run src/lib/components/ShortlistTray.test.ts src/routes/Search.test.ts'
```

### Step 2 — GREEN: component, row and page wiring

Create `ShortlistTray.svelte`:

```svelte
<script lang="ts">
  import type { SearchResult } from '../api';

  interface Props {
    works: SearchResult[];
    signedIn: boolean;
    note?: string;
    onremove?: (workId: string) => void;
  }
  let { works, signedIn, note = '', onremove }: Props = $props();

  function words(value: number): string {
    return value.toLocaleString('en-US');
  }

  function availability(work: SearchResult): string {
    switch (work.provenance) {
      case 'hosted': return 'Readable here';
      case 'hosted_locked': return 'Hosted, access needed';
      case 'referenced': return 'Reference only · text not held';
      default: return 'source unmeasured';
    }
  }
</script>

<section class="shortlist" aria-labelledby="shortlist-title">
  <h2 id="shortlist-title">Shortlist</h2>
  {#if !signedIn}
    <p>Sign in to keep a shortlist. Nothing is saved on this device.</p>
  {:else if works.length === 0}
    <p>No works shortlisted yet. Use “Shortlist” on a result to add one.</p>
  {:else}
    <ol class="shortlist-items">
      {#each works as work (work.work_id)}
        <li>
          <a href={`/works/${work.work_id}`}>{work.title}</a>
          <span>{words(work.word_count)} words</span>
          <button
            type="button"
            aria-label={`Remove ${work.title} from shortlist`}
            onclick={() => onremove?.(work.work_id)}
          >Remove</button>
        </li>
      {/each}
    </ol>
    <div class="compare-scroll">
      <table>
        <caption>Compare shortlisted works</caption>
        <thead>
          <tr>
            <th scope="col">Fact</th>
            {#each works as work (work.work_id)}<th scope="col">{work.title}</th>{/each}
          </tr>
        </thead>
        <tbody>
          <tr><th scope="row">Author</th>{#each works as work (work.work_id)}<td>{work.author_handle}</td>{/each}</tr>
          <tr><th scope="row">Words</th>{#each works as work (work.work_id)}<td>{words(work.word_count)}</td>{/each}</tr>
          <tr><th scope="row">Availability</th>{#each works as work (work.work_id)}<td>{availability(work)}</td>{/each}</tr>
        </tbody>
      </table>
    </div>
    {#if note}<p class="shortlist-note">{note}</p>{/if}
  {/if}
</section>

<style>
  .shortlist { margin: var(--space-5) 0; padding: var(--space-3); border: 1px solid var(--row-rule); }
  .shortlist-items { list-style: none; margin: 0 0 var(--space-3); padding: 0; }
  .shortlist-items li { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); padding: var(--space-1) 0; }
  .shortlist-items button { min-height: 44px; min-width: 44px; }
  .compare-scroll { overflow-x: auto; }
  table { border-collapse: collapse; width: 100%; font-size: var(--text-sm); }
  caption { text-align: left; font-weight: 600; margin-bottom: var(--space-2); }
  th, td { border-bottom: 1px solid var(--row-rule); padding: var(--space-1) var(--space-2); text-align: left; white-space: nowrap; }
  .shortlist-note { color: var(--text-3); margin: var(--space-2) 0 0; }
</style>
```

In `WorkRow.svelte`, add optional props `shortlisted = false`, `signedIn = false`, `onshortlist?: (next: boolean) => void`, and inside `<p class="facts">` after the availability span:

```svelte
{#if signedIn}
  <button
    type="button"
    class="shortlist-button"
    aria-pressed={shortlisted ? 'true' : 'false'}
    aria-label={`${shortlisted ? 'Remove' : 'Add'} ${title} ${shortlisted ? 'from' : 'to'} shortlist`}
    onclick={() => onshortlist?.(!shortlisted)}
  >{shortlisted ? 'On shortlist' : 'Shortlist'}</button>
{/if}
```

Add `.facts .shortlist-button { min-height:44px;min-width:44px; }` to its style block. Do not change the title link, provenance words, or status words.

In `Search.svelte`, import `clearWorkReadingStatus`, `fetchWorkReadingStatus`, `setWorkReadingStatus`, `type SearchResult` and `ShortlistTray`. Add state:

```ts
  let shortlistedIds = $state<string[]>([]);
  let shortlistNote = $state('');
  let signedIn = $derived(session.isSignedIn);
```

After `results = hits` in `runSearch`, call `void loadShortlist()`. Add:

```ts
  async function loadShortlist() {
    if (!signedIn || !results) { shortlistedIds = []; return; }
    const ids = results.items.map((item) => item.work_id);
    const checks = await Promise.all(
      ids.map((id) => fetchWorkReadingStatus(id).catch(() => null)),
    );
    shortlistedIds = ids.filter((_, index) => checks[index]?.status === 'want-to-read');
  }

  async function toggleShortlist(work: SearchResult, next: boolean) {
    if (!signedIn) return;
    if (next && !shortlistedIds.includes(work.work_id) && shortlistedIds.length >= 4) {
      shortlistNote = 'Four works is the comparison limit. Remove one before adding another.';
      return;
    }
    shortlistNote = '';
    if (next) await setWorkReadingStatus(work.work_id, 'want-to-read');
    else await clearWorkReadingStatus(work.work_id);
    shortlistedIds = next
      ? [...shortlistedIds, work.work_id]
      : shortlistedIds.filter((id) => id !== work.work_id);
  }

  let shortlistedWorks = $derived(
    results?.items.filter((item) => shortlistedIds.includes(item.work_id)) ?? [],
  );
```

Pass `shortlisted={shortlistedIds.includes(item.work_id)}`, `{signedIn}` and `onshortlist={(next) => void toggleShortlist(item, next)}` to each `WorkRow`. Render `<ShortlistTray works={shortlistedWorks} {signedIn} note={shortlistNote} onremove={(id) => void toggleShortlist({ work_id: id, title: '', author_handle: '', word_count: 0, score: 0 }, false)} />` above `Results`. The remove path only needs `work_id`; no invented metadata is displayed.

Expected GREEN:

```sh
node node_modules/vitest/vitest.mjs run src/lib/components/ShortlistTray.test.ts src/routes/Search.test.ts
```

Expected: both files pass, 0 failed. Paste the real counts.

### Step 3 — mutation proof

Mutate the signed-out sentence to `Sign in to save works.`; `ShortlistTray.test.ts` must fail. Mutate `setWorkReadingStatus(work.work_id, 'want-to-read')` to `setWorkReadingStatus(work.work_id, 'reading')`; the Search test must fail. Restore both byte-for-byte and paste outputs.

### Step 4 — live acceptance

After the final deploy, a signed-in probe must show one shortlist button per result, a `Compare shortlisted works` table after one click, and a persisted row after reload. A signed-out probe must show the exact empty-state sentence and no localStorage writes. XW-1 and the Polaris bar stay untouched.

### Status

Closed 2026-11-28. Reused `want-to-read` work reading status as the persisted shortlist; no new table, migration, endpoint or localStorage write.

```text
# RED — owning component test before the component existed:
FAIL  src/lib/components/ShortlistTray.test.ts
Error: Failed to resolve import "./ShortlistTray.svelte"
Test Files  1 failed (1)
Tests  no tests
RED_B_EXIT=1

# Host note: the first two-file Vitest arm stalled on its own esbuild service
# (futex_do_wait, 0.1% CPU, load 34–41). Only its own PIDs were killed.
# A known-good file then passed in 76s, isolating host startup from the new code:
✓ src/lib/components/WorkRow.test.ts (5 tests)
Test Files  1 passed (1)
Tests  5 passed (5)
PROBE_EXIT=0

# First GREEN attempt — two assertion faults, both in tests:
Tests  2 failed | 31 passed (33)
GREEN_EXIT=1
# 1. Existing M71-03 test still expected "Points elsewhere" from UIR-2;
#    the product now says "Reference only · text not held". Assertion updated.
# 2. The new test expected a referenced work in the compare table but only
#    shortlisted the hosted work. Both works are now shortlisted.

# Final GREEN:
✓ src/lib/components/ShortlistTray.test.ts (1 test) 152ms
✓ src/routes/Search.test.ts (32 tests) 1105ms
Test Files  2 passed (2)
      Tests  33 passed (33)
GREEN_EXIT=0

# Mutation 1 — signed-out sentence -> "Sign in to save works.":
FAIL  ShortlistTray > explains the signed-out empty state without touching localStorage
Tests  1 failed (1)
MUT1_EXIT=1
# Restored byte-for-byte.

# Mutation 2 — persisted status -> "reading":
FAIL  Search page > shortlists a result through the work status API and compares it
Tests  1 failed | 31 passed (32)
MUT2_EXIT=1
# Restored byte-for-byte; GREEN above applies to the restored tree.
```

Live signed-in/signed-out acceptance is deferred to the final deploy and re-score.

---

## UIR-11 — constrained search names what it does not apply and humanises source clocks

### Files

- `crates/app/src/routes/search_page.rs` — add `human_source_day`, use it where the result line is built.
- `crates/app/tests/search_page.rs` — two owning tests.

### Step 1 — RED

Add to `harness.seed()` after the `works` loop:

```rust
self.exec(&format!(
    "INSERT INTO library_items (id, account_id, source_key, source_work_key, title,
                                source_url, source_updated_at, created_at, updated_at, version)
     VALUES ('01959000-0000-4000-8000-0000000001a1','{ACCOUNT}','archive','harbour-lights',
             'Harbour Lights','https://example.invalid/harbour','2026-01-02T03:04:05Z',
             '2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',1)"
))
.await;
```

Add two tests:

```rust
#[tokio::test]
async fn unapplied_constraints_are_named_instead_of_implied() {
    let harness = Harness::new("unapplied").await;
    harness.seed().await;

    let (status, body) = get(
        harness.client(),
        "/search?q=Harbour&warning=major&availability=hosted&reading_status=want-to-read",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("These constraints are not applied by the document search"),
        "a constraint must never be silently claimed: {body}"
    );
    for name in ["warning=major", "availability=hosted", "reading_status=want-to-read"] {
        assert!(body.contains(name), "missing named constraint {name}: {body}");
    }
}

#[tokio::test]
async fn a_source_clock_is_humanised_without_inventing_precision() {
    let harness = Harness::new("human-clock").await;
    harness.seed().await;

    let (status, body) = get(harness.client(), "/search?q=Harbour", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("updated 2 Jan 2026"), "human clock expected: {body}");
    assert!(
        !body.contains("2026-01-02T03:04:05Z"),
        "a raw ISO clock must not reach the reader: {body}"
    );
}
```

Run only:

```sh
ssh thinkcentre 'cd /personal/documents/code/rust/darkhold && CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test search_page'
```

Expected RED: both new tests fail, the old five remain green. Paste the real output.

### Step 2 — GREEN

Add above `fn default_limit()` in `search_page.rs`:

```rust
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun",
    "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Render the source's own calendar day without claiming a time-of-day precision the source may
/// not have. An unreadable clock is named, never echoed as an ISO blob or guessed.
fn human_source_day(raw: &str) -> String {
    let Some(date) = raw.get(..10) else {
        return "source clock unreadable".to_string();
    };
    let parts = date.split('-').collect::<Vec<_>>();
    let [year, month, day] = parts.as_slice() else {
        return "source clock unreadable".to_string();
    };
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<u32>(),
        month.parse::<usize>(),
        day.parse::<u32>(),
    ) else {
        return "source clock unreadable".to_string();
    };
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return "source clock unreadable".to_string();
    }
    format!("{day} {} {year}", MONTHS[month - 1])
}
```

Replace the `source_updated_at` append block with:

```rust
if !hit.source_updated_at.trim().is_empty() {
    source.push_str(&format!(" · updated {}", human_source_day(&hit.source_updated_at)));
}
```

Rerun the same targeted command. Expected GREEN: all seven tests pass.

### Step 3 — mutation proof

Mutate the renderer to `source.push_str(&format!(" · updated {}", hit.source_updated_at));`; the clock test must fail. Restore. Mutate the not-applied sentence to `These constraints are applied by the document search.`; the honesty test must fail. Restore. Paste both outputs.

### Step 4 — live acceptance

After the final deploy, `/search?q=Harbour` must show `updated 2 Jan 2026` where a source clock exists, `/search?q=Harbour&warning=major` must still name `warning=major` as not applied, and the JSON API must be unchanged. XW-1 and the Polaris bar stay untouched.

### Status

Closed 2026-11-28. Kept warning/availability/reading-status explicitly named as not applied; added a human source-day renderer at the document-search edge.

```text
# Canonical RED:
test result: FAILED. 7 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.91s
RED_EXIT=101
# The failing test was a_source_clock_is_humanised_without_inventing_precision.
# unapplied_constraints_are_named_instead_of_implied already passed.

# First GREEN attempt:
test result: FAILED. 7 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 106.79s
GREEN_EXIT=101
# Cause was the test fixture: the library_items row omitted work_id, so the search
# query could not attach its source clock and printed "source unmeasured".
# The fixture was corrected to include work_id='{PUBLIC_A}'. Production unchanged.

# Final GREEN after fixture correction:
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 21.08s
GREEN_EXIT=0

# Host note: the durable rerun was necessary because the first /tmp log arm was
# lost across an interruption; the tracked rerun wrote target/uir11-green2.log.
```

Mutant 1a (raw ISO clock, helper left unused) gave `MUT1_EXIT=101` but failed only because `build.warnings` denies an unused function, not because the assertion broke. Rejected: a red that does not exercise the claim is not proof. Restored the call and mutated the month inside the still-used helper instead.

```text
# Mutant 1b — month shifted with saturating_sub(2) still printed Jan:
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 7 filtered out; finished in 18.97s
MUT1B_EXIT=0
# Rejected: saturating_sub clamps January to 0, so the mutation never changed the output.

# Mutant 1c — month uses month % 12, making January render Feb:
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 7 filtered out; finished in 79.83s
MUT1C_EXIT=101
# Rendered "Source: archive · updated 2 Feb 2026"; assertion wanted "2 Jan 2026".
# Restored MONTHS[month - 1] byte-for-byte.
```

```text
# Mutant 2 — "not applied" -> "applied":
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 7 filtered out; finished in 53.63s
MUT2_EXIT=101
# Rendered "These constraints are applied by the document search: ..."; assertion required "not applied".
# Restored byte-for-byte.
```

Live signed-out/signed-in DOM acceptance is deferred to the final deploy and re-score. XW-1 and the Polaris bar were untouched throughout.

Final restored-tree confirmation:

```text
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 63.69s
FINAL_EXIT=0
```

---

## UIR-12 — reader wayfinding and one word count

### Files

- `crates/app/src/routes/work_page.rs` — make `grouped_count` reusable.
- `crates/app/src/routes/reader_page.rs` — pass a canonical count into import normalisation; name the back link.
- `crates/app/src/routes/reader_page.rs` — `ui_tests` module: add a word-count test.
- `crates/app/tests/reader_page.rs` — integration test for the named back path.

### Step 1 — RED

In `reader_page.rs`'s `ui_tests` module add:

```rust
#[test]
fn an_imported_word_count_uses_the_work_projection() {
    let html = "<p>Words: 6220</p><p>Prose.</p>";
    let out = normalize_imported_body(html, None, Some(5367));
    assert!(
        out.contains("<p class=\"reader-imported-meta\">Words: 5,367</p>"),
        "one projection must own the word count: {out}"
    );
    assert!(!out.contains("6220"), "raw source count leaked: {out}");
    assert!(out.contains("Prose."));
}
```

At the end of `crates/app/tests/reader_page.rs` add:

```rust
#[tokio::test]
async fn the_reader_names_its_back_path() {
    let harness = Harness::new("back-path").await;
    let mut client = harness.client();
    let (work_id, first_unit, _) =
        published_work_with_two_units(&mut client, "backreader").await;

    let (status, body, _) = client
        .get(&format!("/works/{work_id}/units/{first_unit}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("aria-label=\"Reading controls\""), "{body}");
    assert!(
        body.contains(&format!("href=\"/works/{work_id}\"")),
        "the link still points to the work: {body}"
    );
    assert!(body.contains(">Back to work</a>"), "name the way back: {body}");
}
```

Run only:

```sh
ssh thinkcentre 'cd /personal/documents/code/rust/darkhold && CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --lib reader_page::ui_tests && CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test reader_page the_reader_names_its_back_path -- --exact'
```

Expected RED: the unit test fails to compile because `normalize_imported_body` takes two arguments, and the integration test fails because the link says `Work`. Paste real output.

### Step 2 — GREEN

1. In `work_page.rs`, change `fn grouped_count(value: i64) -> String {` to `pub(crate) fn grouped_count(value: i64) -> String {`.

2. In `reader_page.rs`, import it:

```rust
use crate::routes::work_page::grouped_count;
```

3. In `normalize_imported_body`, change the signature to `fn normalize_imported_body(html: &str, work_title: Option<&str>, work_words: Option<i64>) -> String`. Immediately after the existing label loop, add:

```rust
    if let Some(total) = work_words.filter(|value| *value > 0) {
        let marker = "<p class=\"reader-imported-meta\">Words:";
        let replacement = format!(" {}", grouped_count(total));
        let mut cursor = 0;
        while let Some(relative) = out[cursor..].find(marker) {
            let start = cursor + relative;
            let value_start = start + marker.len();
            let Some(value_end) = out[value_start..].find("</p>") else {
                break;
            };
            let end = value_start + value_end;
            out.replace_range(value_start..end, &replacement);
            cursor = value_start + replacement.len();
        }
    }
```

4. Update every existing `ui_tests` call to pass a third argument `None`.

5. In `read_unit_page`, compute the same projection the work page uses and pass it at the sanitising edge:

```rust
    let work_words: i64 = units
        .iter()
        .filter(|unit| unit.current_revision_id.is_some())
        .map(|unit| unit.word_count)
        .sum();
```
   and change the `normalize_imported_body(...)` call to pass `Some(work_words)` after `Some(&work.title)`.

6. In `render_page`, change the Reading controls link text from `Work` to `Back to work`. Keep the href and all other links unchanged.

Rerun both targeted commands from Step 1. Expected GREEN: four `ui_tests` pass and the named back-path integration test passes. Paste real output.

### Step 3 — mutation proof

Mutate the link text back to `Work`; the integration test must fail. Mutate the canonical replacement to the raw `total.to_string()`; the unit test must fail. Restore both byte-for-byte and paste outputs.

### Step 4 — live acceptance

After the final deploy, the reader at the pinned measurement URL must show an explicit `Back to work` control in Reading controls, must show no `6220` next to a server-projected `5,367`, and must still carry no site nav, points or badge. ADR 0033/0034 invariants hold.

### Status

Closed 2026-11-28. The Reading controls back link is named `Back to work`, and an imported `Words:` line is replaced by the server's own readable-unit sum through the shared `grouped_count`.

```text
# Canonical RED — unit test:
error[E0061]: this function takes 2 arguments but 3 arguments were supplied
RED_UNIT_EXIT=101

# Canonical RED — integration test:
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 11 filtered out; finished in 73.67s
RED_INT_EXIT=101

# GREEN — restored implementation:
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 305 filtered out; finished in 0.01s
GREEN_UNIT_EXIT=0
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 24.70s
GREEN_INT_EXIT=0
```

```text
# Mutant 1 — back label reverted to "Work":
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 11 filtered out; finished in 11.55s
MUT1_EXIT=101
# Restored "Back to work" byte-for-byte.
```

```text
# Mutant 2 — word count not grouped (total + 1):
test result: FAILED. 4 passed; 1 failed; 0 ignored; 0 measured; 305 filtered out; finished in 2.17s
MUT2_EXIT=101
# Restored grouped_count(total) byte-for-byte.
```

Live wayfinding and word-count DOM acceptance are deferred to the final deploy and re-score. ADR 0033/0034 invariants were not touched.

Final restored-tree confirmation:

```text
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 305 filtered out; finished in 0.49s
FINAL_UNIT_EXIT=0
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 27.67s
FINAL_INT_EXIT=0
```

---

## UIR-13 — a real skip path and a first-four comparison (2026-11-30)

### Why

The live audit measured `skip=1` on search/work but the target `id="main"` is absent on all four server surfaces; landing and reader have no skip link. Signed-out search has no comparison surface.

### Step 1 — RED tests

Add to `crates/app/tests/work_page.rs`, in the skip-link test:

```rust
assert!(body.contains("<main id=\"main\""), "skip target missing: {body}");
```

Add to `crates/app/tests/search_page.rs` a test after the anonymous document test:

```rust
#[tokio::test]
async fn a_result_set_offers_a_first_four_comparison() {
    let harness = Harness::new("compare").await;
    harness.seed().await;
    let (status, body) = get(harness.client(), "/search?q=harbour", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body.contains("Compare the first four results"),
        "the result set needs a comparison surface: {body}"
    );
    assert!(body.contains("<th scope=\"row\">Author</th>"), "{body}");
    assert!(body.contains("<td>harbourkeeper</td>"), "{body}");
    assert!(body.contains("<td>archive</td>"), "{body}");
}
```

Add to `crates/app/tests/landing_page.rs`, inside `the_landing_page_is_a_document_with_no_script`:

```rust
assert!(
    body.contains("class=\"skip-link\"") && body.contains("href=\"#main\""),
    "the landing page needs a skip path: {body}"
);
assert!(body.contains("<main id=\"main\""), "skip target missing: {body}");
```

Add to `crates/app/tests/reader_page.rs`, inside `the_reader_names_its_back_path`:

```rust
assert!(body.contains("class=\"skip-link\""), "reader skip link missing: {body}");
assert!(body.contains("<main id=\"main\""), "reader skip target missing: {body}");
```

Run:

```bash
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test work_page the_work_page_names_absent_facts_once_and_uses_a_real_provenance_sentence -- --exact
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test search_page a_result_set_offers_a_first_four_comparison -- --exact
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test landing_page the_landing_page_is_a_document_with_no_script -- --exact
CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 cargo test -p darkhold-app --test reader_page the_reader_names_its_back_path -- --exact
```

Expected RED: the new assertions name the missing `id="main"`, the missing comparison section, and the missing landing/reader skip link.

### Step 2 — implementation

- `crates/app/src/routes/work_page.rs`, `search_page.rs`, `landing_page.rs`, `reader_page.rs`: open `main` as `page.open("main", &[("id", "main")]);` (reader and landing may keep their existing class/attributes; add the id to the attribute list).
- `landing_page.rs`: before `page.raw(&docs::site_nav_html(...))`, emit:
  ```rust
  page.open("a", &[("class", "skip-link"), ("href", "#main")])
      .text("Skip to content")
      .close("a");
  ```
  Append to the landing style block:
  ```css
  a.skip-link{position:absolute;left:var(--space-3,1rem);top:-4rem;z-index:20;background:var(--surface-1,#fffdfa);color:var(--text-1,#202b25);padding:.6rem .9rem;border:1px solid currentColor}
  a.skip-link:focus{top:var(--space-2,.5rem)}
  ```
- `reader_page.rs`: before the reader header, emit the same skip link. Add the same two CSS rules to the inline style block before `page.close("head")`.
- `search_page.rs`: add `SearchResult` to the import. Add a helper:
  ```rust
  fn source_label(hit: &SearchResult) -> String {
      let mut source = if hit.source_key.trim().is_empty() {
          "source unmeasured".to_string()
      } else {
          format!("Source: {}", hit.source_key)
      };
      if !hit.source_updated_at.trim().is_empty() {
          source.push_str(&format!(" · updated {}", human_source_day(&hit.source_updated_at)));
      }
      source
  }
  ```
  Use `source_label(hit)` in the result row. After `page.close("ul")`, add:
  ```rust
  let first_four: Vec<&SearchResult> = hits.iter().take(4).collect();
  if first_four.len() >= 2 {
      page.open("section", &[("class", "compare"), ("aria-labelledby", "compare-title")]);
      page.open("h2", &[("id", "compare-title")])
          .text("Compare the first four results")
          .close("h2");
      page.open("p", &[("class", "compare-note")])
          .text("The same result order, with the facts that separate these works.")
          .close("p");
      page.open("div", &[("class", "compare-scroll")]);
      page.open("table", &[]);
      page.open("caption", &[])
          .text("Title, author, words and source for the first four results.")
          .close("caption");
      page.open("thead", &[]);
      page.open("tr", &[]);
      for label in ["Title", "Author", "Words", "Source"] {
          page.open("th", &[("scope", "col")]).text(label).close("th");
      }
      page.close("tr");
      page.close("thead");
      page.open("tbody", &[]);
      for hit in &first_four {
          page.open("tr", &[]);
          page.open("th", &[("scope", "row")]);
          page.open("a", &[("href", &format!("/works/{}", hit.work_id))])
              .text(&hit.title)
              .close("a");
          page.close("th");
          page.open("td", &[]).text(&hit.author_handle).close("td");
          page.open("td", &[]).text(hit.word_count.to_string()).close("td");
          page.open("td", &[]).text(&source_label(hit)).close("td");
          page.close("tr");
      }
      page.close("tbody");
      page.close("table");
      page.close("div");
      page.close("section");
  }
  ```
  Add CSS to the search page inline style (or `document.rs` `DOC_CSS`):
  ```css
  .compare{margin-top:var(--space-5);border-top:1px solid var(--row-rule);padding-top:var(--space-3)}
  .compare-note{color:var(--text-3);font-size:var(--text-sm)}
  .compare-scroll{overflow-x:auto}
  .compare table{border-collapse:collapse;width:100%;font-size:var(--text-sm)}
  .compare caption{text-align:left;color:var(--text-3);margin-bottom:var(--space-2)}
  .compare th,.compare td{border-bottom:1px solid var(--row-rule);padding:var(--space-1) var(--space-2);text-align:left;vertical-align:top}
  ```

### Step 3 — mutation proof

- Remove `id="main"` from the work page; the work-page test must fail.
- Remove "Compare the first four results"; the search test must fail.
- Remove the landing skip link; the landing test must fail.
- Restore all three byte-for-byte.

### Step 4 — live acceptance

After the deploy, the same browser probe must report `skip=1` on home, search, work and reader, `main=1`, and the search route must contain `Compare the first four results`; no new overflow or contrast failures at 1440 or 390.

### Status

Closed 2026-11-30. Work/search/landing/reader mains now carry `id="main"`; landing and reader emit the skip link; signed-out search shows a first-four comparison table with title, author, words and source.

```text
# RED — four owning tests:
work: FAILED. 0 passed; 1 failed; finished in 22.00s; RED_WORK=101
search: FAILED. 0 passed; 1 failed; finished in 60.21s; RED_SEARCH=101
landing: FAILED. 0 passed; 1 failed; finished in 20.85s; RED_LANDING=101
reader: FAILED. 0 passed; 1 failed; finished in 8.19s; RED_READER=101

# GREEN — after the type fix:
work: ok. 1 passed; finished in 35.49s; GREEN_WORK=0
search: ok. 1 passed; finished in 14.53s; GREEN_SEARCH=0
landing: ok. 1 passed; finished in 7.44s; GREEN_LANDING=0
reader: ok. 1 passed; finished in 8.37s; GREEN_READER=0

# Mutations:
skip target removed: FAILED. 0 passed; 1 failed; MUT1=101
comparison heading removed: FAILED. 0 passed; 1 failed; MUT2=101
landing skip link removed: FAILED. 0 passed; 1 failed; MUT3=101

# Final restored tree:
work: ok. 1 passed; FINAL_WORK=0
search: ok. 1 passed; FINAL_SEARCH=0
landing: ok. 1 passed; FINAL_LANDING=0
reader: ok. 1 passed; FINAL_READER=0
```

Live acceptance waits on the final deploy; the probe must now report `skip=1` on all four surfaces and the comparison heading on `/search?q=Planeswalker`.

---

## Later cards — ordering only

Detailed steps are written immediately before starting each card, using the facts the previous card leaves in the tree.

1. **Final — deploy and re-score.** Fresh release build on thinkcentre, live probe with canary, same zip hash, same rubric, weighted total ≥ 8.28. Full repository gate once; then update spec, plan, roadmap, DECISIONS and handoff with the final hash and evidence path.
