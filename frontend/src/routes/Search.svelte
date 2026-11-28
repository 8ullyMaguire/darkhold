<script lang="ts">
  import { onMount } from 'svelte';
  import {
    ApiError,
    clearSearchHistory,
    clearWorkReadingStatus,
    createCatalogueView,
    createSearchAlert,
    fetchSearchHistory,
    fetchWorkReadingStatus,
    fetchWordHistogram,
    searchWorks,
    setWorkReadingStatus,
    type SearchHistoryEntry,
    type SearchResult,
    type SearchResultList,
  } from '../lib/api';
  import { session } from '../lib/session.svelte';
  import Combobox from '../lib/components/Combobox.svelte';
  import EmptyState from '../lib/components/EmptyState.svelte';
  import FacetPanel from '../lib/components/FacetPanel.svelte';
  import QueryStatePanel from '../lib/components/QueryStatePanel.svelte';
  import WordHistogram from '../lib/components/WordHistogram.svelte';
  import ErrorSummary from '../lib/components/ErrorSummary.svelte';
  import Skeleton from '../lib/components/Skeleton.svelte';
  import ShortlistTray from '../lib/components/ShortlistTray.svelte';
  import WorkRow from '../lib/components/WorkRow.svelte';

  type FilterField = 'fandom' | 'tag' | 'mood' | 'rating' | 'language' | 'status';

  /**
   * What the status dropdown shows and what the query language accepts.
   *
   * `status:` in the query language renders `works.lifecycle` (`published`, `draft`, …) — a
   * different column from `works.completion`, which is what "Complete / In-Progress / Hiatus"
   * means. Until 2026-11-02 this page sent `status:"Complete"`, so its only three options matched
   * no row at all and a reader refining by completion got an empty page that looked like a
   * working filter.
   */
  const COMPLETION_VALUES: Record<string, string> = {
    Complete: 'complete',
    'In-Progress': 'in_progress',
    Hiatus: 'hiatus',
  };

  const FILTER_OPTIONS: Record<FilterField, string[]> = {
    fandom: ['Any fandom'],
    tag: ['Any tag'],
    mood: ['Angst', 'Fluff', 'Humor', 'Romance', 'Drama', 'Hurt/Comfort'],
    rating: ['General', 'Teen', 'Mature', 'Explicit'],
    language: ['English', 'Spanish', 'French', 'German', 'Japanese', 'Chinese', 'Korean'],
    status: ['Complete', 'In-Progress', 'Hiatus'],
  };

  let query = $state('');
  let scopedTerm = $state('');
  let results = $state<SearchResultList | null>(null);
  /** The real distribution under the current query, loaded beside the hits (M71-12). */
  let histogram = $state<Awaited<ReturnType<typeof fetchWordHistogram>> | null>(null);
  let loading = $state(false);
  let error = $state<unknown>(null);
  let searched = $state(false);
  let shortlistedIds = $state<string[]>([]);
  let shortlistNote = $state('');
  let signedIn = $derived(session.isSignedIn);
  let savingSearch = $state(false);
  let saveNote = $state<string | null>(null);

  let selectedField = $state<FilterField>('fandom');
  let selectedValue = $state('');
  let selectedFilters = $state<{ field: FilterField; value: string; excluded: boolean }[]>([]);

  // Word-count range. Two number inputs rather than a slider: a slider cannot
  // express "any minimum" and "any maximum" independently, and a reader who
  // wants "everything over 10k" has to be able to leave the upper bound empty.
  //
  // Typed as `string | number | null` because `bind:value` on `type="number"`
  // hands back a number when it can and `null` when the field is cleared, so
  // the state is not a string and every read has to go through `bound`.
  let minWords = $state<string | number | null>('');
  let maxWords = $state<string | number | null>('');

  /**
   * Reads one bound as trimmed text. `bind:value` on a number input yields a
   * number, and `null` once cleared, so this is the single place that knows it.
   */
  function bound(value: string | number | null): string {
    return value === null || value === undefined ? '' : String(value).trim();
  }

  // §9.6 / M47-08b: this pseud's own last searches. Empty for a signed-out reader, and for one
  // who has never searched, and in both cases the row is not rendered at all — which is why the
  // 401 from `fetchSearchHistory` is swallowed into "none" rather than shown as an error.
  let history = $state<SearchHistoryEntry[]>([]);
  /** False when the reader turned `search.record_history` off: what is shown is what is stored. */
  let recording = $state(true);

  async function loadHistory() {
    try {
      const view = await fetchSearchHistory();
      history = view.items;
      recording = view.recording;
    } catch {
      history = [];
    }
  }

  /** Copy/paste restores exactly the query that produced the visible result set. */
  function syncUrl(fullQuery: string) {
    const url = new URL(window.location.href);
    if (fullQuery.trim()) url.searchParams.set('q', fullQuery.trim());
    else url.searchParams.delete('q');
    window.history.replaceState(window.history.state, '', `${url.pathname}${url.search}`);
  }

  onMount(() => {
    const fromUrl = new URL(window.location.href).searchParams.get('q');
    if (fromUrl) {
      query = fromUrl;
      void runSearch();
    }
    void loadHistory();
  });

  /** Re-run a query from the history row, without a second trip to the server for the text. */
  function runFromHistory(entry: SearchHistoryEntry) {
    query = entry.query;
    void runSearch();
  }

  async function forgetHistory() {
    // Optimistic and unconditional: the list is a convenience the reader just asked to clear,
    // and showing a spinner while a three-row DELETE lands would be longer than the result.
    history = [];
    try {
      await clearSearchHistory();
    } catch {
      // Nothing to report: the next `loadHistory` restores the truth, and a failed clear that
      // left an empty row on screen is a smaller lie than an error banner over a search page.
    }
    void loadHistory();
  }

  let debounceTimer: ReturnType<typeof setTimeout> | null = null;

  function onInput() {
    if (debounceTimer) clearTimeout(debounceTimer);
    if (query.trim().length === 0 && !hasAnyFilter()) {
      results = null;
      searched = false;
      return;
    }
    debounceTimer = setTimeout(() => {
      void runSearch();
    }, 300);
  }

  function addFilter() {
    if (!selectedValue || selectedValue.startsWith('Any ')) return;
    selectedFilters = [...selectedFilters, { field: selectedField, value: selectedValue, excluded: false }];
    selectedValue = '';
    void runSearch();
  }

  /**
   * "Complete, under 10k" — idea 22 of the reader audit, which asked for a named preset for two
   * parameters the search already accepts rather than for a new filter.
   *
   * It rewrites the two controls a reader would otherwise set by hand and then runs, because a
   * preset that only fills the form makes the reader press Search again to learn what it did.
   * Re-applying is idempotent: the completion filter is replaced, not appended, so clicking twice
   * cannot send `completion:"complete" AND completion:"complete"`.
   */
  /** FS-01: crossover is a query mode, not a second filter model. */
  function applyCrossover(mode: 'exclude' | 'only') {
    const term = `crossover:${mode}`;
    // Two crossover modes in one query are a contradiction, not a refinement.
    const rest = query
      .split(/\s+AND\s+/)
      .map((part) => part.trim())
      .filter((part) => part && !part.startsWith('crossover:'))
      .join(' AND ');
    query = rest ? `${rest} AND ${term}` : term;
    void runSearch();
  }

  function applyShortCompletePreset() {
    minWords = '';
    maxWords = 10_000;
    selectedFilters = [
      ...selectedFilters.filter((f) => f.field !== 'status'),
      { field: 'status', value: 'Complete', excluded: false },
    ];
    void runSearch();
  }

  function removeFilter(index: number) {
    selectedFilters = selectedFilters.filter((_, i) => i !== index);
    void runSearch();
  }

  /** FS-03: one click flips a tag/fandom/mood/rating/language chip from must to must-not. */
  function flipFilter(index: number) {
    selectedFilters = selectedFilters.map((filter, i) =>
      i === index ? { ...filter, excluded: !filter.excluded } : filter,
    );
    void runSearch();
  }

  function clearWordRange() {
    minWords = '';
    maxWords = '';
    void runSearch();
  }

  function hasAnyFilter(): boolean {
    return selectedFilters.length > 0 || bound(minWords) !== '' || bound(maxWords) !== '';
  }

  /**
   * The range as a single `..` term, which is the spelling the query language
   * documents. A bound the reader left blank is simply absent, so an untouched
   * form contributes nothing rather than a bare `words:>` the server rejects
   * with a 422 -- a reader would see an error for a field they only focused.
   *
   * Two number inputs rather than a slider: a slider cannot express "any
   * minimum and no maximum", which is the common case.
   */
  function wordRangeTerm(): string | null {
    const min = bound(minWords);
    const max = bound(maxWords);
    const ok = (v: string) => /^\d+$/.test(v);
    if (min && max) {
      if (!ok(min) || !ok(max)) return null;
      // Backwards bounds cannot match anything, and the server rejects the
      // query outright. Dropping the range here is quieter than a 422, but it
      // is the difference between a reader who typed the numbers in the wrong
      // order getting their other filters back and getting an error page.
      if (Number(min) > Number(max)) return null;
      return `words:${min}..${max}`;
    }
    if (min && ok(min)) return `words:>=${min}`;
    if (max && ok(max)) return `words:<=${max}`;
    return null;
  }

  function buildQuery(): string {
    const freeText = query.trim();
    const filterParts = selectedFilters.map((f) => {
      // The one field whose name and value are not the ones on screen: see COMPLETION_VALUES.
      const term =
        f.field === 'status'
          ? `completion:"${COMPLETION_VALUES[f.value] ?? f.value}"`
          : `${f.field}:"${f.value}"`;
      return f.excluded ? `-${term}` : term;
    });
    const range = wordRangeTerm();
    if (range) filterParts.push(range);
    if (freeText && filterParts.length > 0) {
      return `${freeText} AND ${filterParts.join(' AND ')}`;
    }
    return freeText || filterParts.join(' AND ');
  }

  async function runSearch() {
    const fullQuery = buildQuery();
    syncUrl(fullQuery);
    if (!fullQuery.trim()) {
      results = null;
      return;
    }
    loading = true;
    error = null;
    searched = true;
    try {
      const [hits, distribution] = await Promise.all([
        searchWorks(fullQuery, 20),
        fetchWordHistogram(fullQuery),
      ]);
      results = hits;
      histogram = distribution;
      void loadShortlist();
      // The server recorded this search (unless the reader turned recording off), so the row
      // is re-read rather than patched locally: the store owns dedupe and the cap, and a local
      // prepend would disagree with it the first time a repeated query moved instead of added.
      void loadHistory();
    } catch (failure) {
      error = failure;
      results = null;
      histogram = null;
    } finally {
      loading = false;
    }
  }

  async function loadShortlist() {
    if (!signedIn || !results) {
      shortlistedIds = [];
      return;
    }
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

  /**
   * M71-11: a facet click becomes a term in the same query language the search box uses. No second filter model.
   * `cadence` has no grammar token here, so it stays a count in the panel and the component gives it no button.
   */
  function facetTerm(facet: string, key: string, label: string): string | null {
    switch (facet) {
      case 'length':
        if (key === 'under_1k') return 'words:<=999';
        if (key === '1k_5k') return 'words:1000..4999';
        if (key === '5k_20k') return 'words:5000..19999';
        if (key === 'over_20k') return 'words:>=20000';
        return null;
      case 'reading_time':
        if (key === 'under_30m') return 'words:<=5999';
        if (key === '30m_90m') return 'words:6000..17999';
        if (key === '90m_2h') return 'words:18000..23999';
        if (key === '2h_5h') return 'words:24000..59999';
        if (key === 'over_5h') return 'words:>=60000';
        return null;
      case 'status':
        return `status:"${key}"`;
      case 'rating':
        return `rating:"${label}"`;
      default:
        return null;
    }
  }

  function onFacetSelect(facet: string, key: string) {
    const label = results?.facets?.find((group) => group.facet === facet)?.buckets.find((b) => b.key === key)?.label ?? key;
    const term = facetTerm(facet, key, label);
    if (!term || query.includes(term)) return;
    query = query.trim() ? `${query.trim()} AND ${term}` : term;
    void runSearch();
  }

  /**
   * M71-15: the server owns the canonical string and the chips. This page has no ordering control, so a `sort` chip
   * cannot be removed here even though the grammar model marks it removable; say so rather than offer a dead button.
   */
  function stateForPanel() {
    const state = results?.state;
    if (!state) return null;
    return {
      ...state,
      chips: state.chips.map((chip) =>
        chip.kind === 'sort'
          ? { ...chip, removable: false, reason: 'this page has no ordering control' }
          : chip,
      ),
    };
  }

  function removeChip(kind: string, value: string) {
    if (kind === 'min_words') minWords = '';
    else if (kind === 'max_words') maxWords = '';
    else {
      query = query
        .split(/\s+AND\s+/)
        .filter((part) => !part.includes(value))
        .join(' AND ');
    }
    void runSearch();
  }

  /** FS-05: narrow the visible result set by appending a plain AND term to its query. */
  function applyScopedSearch(event: Event) {
    event.preventDefault();
    const term = scopedTerm.trim();
    if (!term || loading) return;
    query = query.trim() ? `${query.trim()} AND ${term}` : term;
    scopedTerm = '';
    void runSearch();
  }

  /**
   * FS-04: save the exact canonical query the reader just ran, then attach one daily alert.
   * A catalogue view is used because a global search string is not a library query; a
   * library view would reinterpret its fields against shelves/tags/statuses.
   */
  async function saveThisSearch() {
    const params = buildQuery().trim();
    if (!params || savingSearch) return;
    saveNote = null;
    if (!session.isSignedIn) {
      saveNote = 'Sign in to save this search and get new matches.';
      return;
    }
    savingSearch = true;
    try {
      const name = params.length > 60 ? `${params.slice(0, 57)}…` : params;
      const view = await createCatalogueView({ name, kind: 'catalogue', params, scope: 'private' });
      await createSearchAlert({ saved_search_id: view.id, frequency: 'daily' });
      saveNote = `Saved as “${name}”; a daily alert is on.`;
    } catch (failure) {
      saveNote =
        failure instanceof ApiError && failure.isAuthRequired
          ? 'Sign in to save this search and get new matches.'
          : `Could not save this search: ${failure instanceof Error ? failure.message : 'unknown error'}`;
    } finally {
      savingSearch = false;
    }
  }

  function onSubmit(e: Event) {
    e.preventDefault();
    if (debounceTimer) clearTimeout(debounceTimer);
    void runSearch();
  }

  function onFieldChange(field: FilterField) {
    selectedField = field;
    selectedValue = '';
  }
</script>

<section class="search-page">
  <header>
    <h1>Search works</h1>
    <p class="lede">
      Find works by title, author, fandom, character, relationship, tag, or mood.
    </p>
  </header>

  <form class="search-form" onsubmit={onSubmit}>
    <input
      type="search"
      bind:value={query}
      oninput={onInput}
      placeholder='e.g. fandom:"Harry Potter" AND tag:draco'
      aria-label="Search query"
    />
    <button type="submit" disabled={loading}>
      {loading ? 'Searching…' : 'Search'}
    </button>
  </form>

  <form class="within-form" onsubmit={applyScopedSearch}>
    <label for="within-results">Search within these results</label>
    <div>
      <input
        id="within-results"
        type="search"
        bind:value={scopedTerm}
        placeholder="Add a word or phrase to the current search"
        disabled={!buildQuery().trim()}
      />
      <button type="submit" disabled={!buildQuery().trim() || loading}>Narrow</button>
    </div>
  </form>

  {#if history.length > 0}
    <div class="history" aria-label="Recent searches">
      <span class="history-label">Recent</span>
      {#each history as entry (entry.query)}
        <button type="button" class="history-chip" onclick={() => runFromHistory(entry)}>
          {entry.query}
        </button>
      {/each}
      <button type="button" class="history-clear" onclick={forgetHistory}>Clear</button>
    </div>
    {#if !recording}
      <p class="history-note">
        New searches are not being kept. <a href="/settings">Search settings</a>
      </p>
    {/if}
  {/if}

  <fieldset class="filters">
    <legend>Refine by</legend>
    <div class="presets">
      <button type="button" class="preset" onclick={applyShortCompletePreset}>
        Complete, under 10k
      </button>
      <button type="button" class="preset" onclick={() => applyCrossover('exclude')}>
        No crossovers
      </button>
      <button type="button" class="preset" onclick={() => applyCrossover('only')}>
        Crossovers only
      </button>
    </div>
    <div class="filter-row">
      <div class="field">
        <label for="filter-field">Field</label>
        <select id="filter-field" bind:value={selectedField} onchange={() => onFieldChange(selectedField)}>
          {#each Object.keys(FILTER_OPTIONS) as field}
            <option value={field}>{field.charAt(0).toUpperCase() + field.slice(1)}</option>
          {/each}
        </select>
      </div>
      <Combobox
        label="Value"
        options={FILTER_OPTIONS[selectedField].map((v) => ({ value: v, label: v }))}
        value={selectedValue}
        onchange={(v) => (selectedValue = v)}
        placeholder="Select a value..."
      />
      <button type="button" class="add-filter" onclick={addFilter} disabled={!selectedValue || selectedValue.startsWith('Any ')}>
        Add
      </button>
    </div>

    {#if selectedFilters.length > 0}
      <ul class="active-filters">
        {#each selectedFilters as filter, i}
          <li>
            <span class="filter-tag" class:excluded={filter.excluded}>{filter.field}: {filter.value}</span>
            <button
              type="button"
              class="flip"
              aria-label={`${filter.excluded ? 'Include' : 'Exclude'} ${filter.field}: ${filter.value}`}
              onclick={() => flipFilter(i)}
            >
              {filter.excluded ? 'Include' : 'Exclude'}
            </button>
            <button type="button" class="remove" onclick={() => removeFilter(i)} aria-label="Remove filter">
              &times;
            </button>
          </li>
        {/each}
      </ul>
    {/if}

    <div class="word-range">
      <div class="field">
        <label for="min-words">Min words</label>
        <input
          id="min-words"
          type="number"
          min="0"
          step="1000"
          inputmode="numeric"
          placeholder="Any"
          bind:value={minWords}
          oninput={onInput}
        />
      </div>
      <div class="field">
        <label for="max-words">Max words</label>
        <input
          id="max-words"
          type="number"
          min="0"
          step="1000"
          inputmode="numeric"
          placeholder="Any"
          bind:value={maxWords}
          oninput={onInput}
        />
      </div>
      {#if bound(minWords) !== '' || bound(maxWords) !== ''}
        <button type="button" class="add-filter" onclick={clearWordRange}>Clear</button>
      {/if}
    </div>
  </fieldset>

  {#if stateForPanel()}
    <QueryStatePanel
      state={stateForPanel()!}
      onremove={removeChip}
      onusequery={(canonical) => {
        query = canonical;
        void runSearch();
      }}
    />
  {/if}

  {#if buildQuery().trim()}
    <div class="save-search" aria-label="Save this search">
      <button type="button" onclick={saveThisSearch} disabled={savingSearch}>
        {savingSearch ? 'Saving…' : 'Save this search'}
      </button>
      {#if saveNote}<p role="status">{saveNote}</p>{/if}
    </div>
  {/if}

  {#if histogram && histogram.buckets.length > 0}
    <WordHistogram
      {histogram}
      pending={loading}
      onselect={(low, high) => {
        minWords = String(low);
        maxWords = String(high);
        void runSearch();
      }}
    />
  {/if}

  {#if results?.facets && results.facets.length > 0}
    <FacetPanel
      facets={results.facets}
      pending={loading}
      facetsOver={results.facets_over ?? ''}
      ageMs={results.facets_computed_at_ms_ago ?? 0}
      selectable={['length', 'reading_time', 'status', 'rating']}
      onselect={onFacetSelect}
    />
  {/if}

  {#if error}
    <ErrorSummary {error} onretry={runSearch} />
  {:else if loading && !results}
    <Skeleton lines={5} label="Searching" />
  {:else if results && results.items.length > 0}
    <ShortlistTray
      works={shortlistedWorks}
      {signedIn}
      note={shortlistNote}
      onremove={(id) => void toggleShortlist({ work_id: id, title: '', author_handle: '', word_count: 0, score: 0 }, false)}
    />
    <h2 class="results-heading">Results</h2>
    <ul class="results">
      {#each results.items as item (item.work_id)}
        <li>
          <!-- M71-03: a dense Archive row. Provenance and status are server facts, not decoration. -->
          <WorkRow
            title={item.title}
            author={item.author_handle}
            words={item.word_count}
            score={item.score}
            href={`/works/${item.work_id}`}
            provenance={item.provenance ?? 'known'}
            status={item.status ?? 'held'}
            shortlisted={shortlistedIds.includes(item.work_id)}
            {signedIn}
            onshortlist={(next) => void toggleShortlist(item, next)}
          />
        </li>
      {/each}
    </ul>
  {:else if searched}
    <EmptyState
      title="No matches found"
      description="Try a different query, or use fielded search like fandom:name, tag:name, mood:name."
    >
      {#snippet action()}
        {#if results?.relaxations && results.relaxations.length > 0}
          <div class="relaxations" aria-label="Ways to widen this search">
            {#each results.relaxations as relaxation (relaxation.query)}
              <button
                type="button"
                onclick={() => {
                  query = relaxation.query;
                  void runSearch();
                }}
              >
                {relaxation.label} ({relaxation.count})
              </button>
            {/each}
          </div>
        {/if}
        <button type="button" onclick={saveThisSearch} disabled={savingSearch}>
          Save and get new matches
        </button>
      {/snippet}
    </EmptyState>
  {:else}
    <EmptyState
      title="Start typing to search"
      description="Search across titles, summaries, authors, and tags."
    />
  {/if}
</section>

<style>
  .results-heading {
    margin: var(--space-5) 0 var(--space-2);
    font-family: var(--font-heading);
    font-size: var(--text-xl);
  }

  .relaxations {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }

  .within-form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }

  .within-form label {
    font-weight: 600;
  }

  .within-form > div {
    display: flex;
    flex: 1 1 18rem;
    gap: var(--space-2);
  }

  .within-form input {
    flex: 1;
  }

  .filter-tag.excluded {
    text-decoration: line-through;
    color: var(--color-muted);
  }

  .active-filters .flip {
    min-height: 2.75rem;
  }

  .save-search {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }

  .save-search button,
  .save-search p {
    margin: 0;
  }

  .search-page {
    max-width: 720px;
    margin: 0 auto;
    padding: var(--space-4);
  }

  header h1 {
    margin-bottom: var(--space-2);
  }

  .lede {
    color: var(--color-muted);
    margin-bottom: var(--space-4);
  }

  .search-form {
    display: flex;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }

  .search-form input {
    flex: 1;
    min-width: 0;
    padding: var(--space-2);
    border: 1px solid var(--color-border);
    border-radius: 4px;
    font-size: var(--text-base);
  }

  .results {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .title {
    font-weight: 600;
  }

  .author {
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .meta {
    color: var(--color-muted);
    font-size: var(--text-xs);
  }

  .filters {
    border: 1px solid var(--color-border);
    border-radius: 4px;
    padding: var(--space-3);
    margin-bottom: var(--space-4);
    /* A fieldset's UA default is `min-width: min-content`, which the filter
       builder's widest row then pushes past a phone's viewport — measured at
       390px, the page scrolled 46px sideways. */
    min-width: 0;
  }

  .filters legend {
    font-weight: 600;
    padding: 0 var(--space-1);
  }

  .history {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin: 0.75rem 0 1rem;
  }
  .history-label {
    color: var(--text-muted);
    font-size: 0.85rem;
  }
  .history-chip {
    background: transparent;
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 0.25rem 0.75rem;
    cursor: pointer;
    font-size: 0.85rem;
    max-width: 22ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .history-chip:hover {
    border-color: var(--accent);
  }
  .history-clear {
    background: none;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 0.8rem;
    text-decoration: underline;
  }
  .history-note {
    color: var(--text-muted);
    font-size: 0.8rem;
    margin: -0.5rem 0 1rem;
  }
  .presets {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 0.75rem;
    flex-wrap: wrap;
  }
  .preset {
    background: var(--surface-2);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 0.35rem 0.9rem;
    cursor: pointer;
    font-size: 0.9rem;
  }
  .preset:hover {
    border-color: var(--accent);
  }
  .filter-row {
    display: flex;
    gap: var(--space-2);
    align-items: flex-end;
    flex-wrap: wrap;
  }

  .filter-row label {
    font-size: var(--text-xs);
    font-weight: 600;
  }

  .filter-row select {
    padding: var(--space-2);
    border: 1px solid var(--color-border);
    border-radius: 4px;
    min-height: 2.75rem;
    font: inherit;
    width: 100%;
    max-width: 100%;
  }

  .add-filter {
    min-height: 2.75rem;
    padding: var(--space-2) var(--space-3);
  }

  .word-range {
    display: flex;
    gap: var(--space-2);
    align-items: flex-end;
    flex-wrap: wrap;
    margin-top: var(--space-2);
  }

  .word-range .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .word-range label {
    font-size: var(--text-xs);
    font-weight: 600;
  }

  .word-range input {
    padding: var(--space-2);
    border: 1px solid var(--color-border);
    border-radius: 4px;
    min-height: 2.75rem;
    font: inherit;
    width: 8rem;
  }

  .active-filters {
    list-style: none;
    padding: 0;
    margin: var(--space-2) 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
  }

  .filter-tag {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-2);
    background: var(--color-surface-alt);
    color: var(--color-primary);
    border-radius: 4px;
    font-size: var(--text-sm);
  }

  .remove {
    background: none;
    border: none;
    color: var(--color-primary);
    cursor: pointer;
    font-size: var(--text-base);
    padding: 0;
  }
</style>
