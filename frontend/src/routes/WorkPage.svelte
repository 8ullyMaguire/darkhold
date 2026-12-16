<script lang="ts">
  /**
   * A work's page (spec §9.1).
   *
   * The same URL answers a contributor with the author's view, so this page
   * says which one it is rather than pretending: a contributor gets a note and
   * a link to the editor, everyone else gets the reading page.
   *
   * It is also where the reader's own things appear — a resume offer, a private
   * rating, the public reviews — and the rule for all three is the same: the
   * page must not offer what the server will refuse. A visitor is told that
   * rating needs an account rather than shown stars that would fail on click.
   */
  import {
    apiFetch,
    fetchDiscussionMode,
    fetchInstanceMeta,
      fetchReviews,
      fetchWholeWork,
      fetchUnit,
      type WholeWork,
      fetchWork,
    fetchWorkMediaReferences,
    fetchWorkNoteLinks,
    recheckWorkNoteLinks,
    fetchWorkPricing,
    getProgress,
    isAuthorWork,
      purchaseWork,
    reportBrokenLink,
      upsertReview,
    type AuthorWork,
    type DiscussionModeResponse,
    type ProgressView,
    type PublicPricingResponse,
    type PublicWork,
      type ReviewView,
      type WorkMediaReferenceView,
    type WorkNoteLinks,
  } from '../lib/api';
  import { ApiError, fetchSimilarWorks, type SurfaceWork } from '../lib/api';
  import { describeCompletionWithSource, describeLifecycle, describeRating, describeVisibility } from '../lib/labels';
  import { handleLinkClick } from '../lib/router';
  import { atlasTitleUrl } from '../lib/atlas';
  import { session } from '../lib/session.svelte.ts';
  import DiscussLink from '../lib/components/DiscussLink.svelte';
  import SimilarWorksRail from '../lib/components/SimilarWorksRail.svelte';
  import ErrorSummary from '../lib/components/ErrorSummary.svelte';
  import NotePanel from '../lib/components/NotePanel.svelte';
  import Rating from '../lib/components/Rating.svelte';
  import ReactionBar from '../lib/components/ReactionBar.svelte';
  import QuickReactions from '../lib/components/QuickReactions.svelte';
  import KudosButton from '../lib/components/KudosButton.svelte';
  import ReadingStatusControl from '../lib/components/ReadingStatusControl.svelte';
  import ResumePrompt from '../lib/components/ResumePrompt.svelte';
  import DnfPanel from '../lib/components/DnfPanel.svelte';
  import Skeleton from '../lib/components/Skeleton.svelte';

  interface GalleryItem {
    id: string;
    media_type: string;
    storage_key: string;
    alt_text: string;
  }

  interface Props {
    workId: string;
  }

  let { workId }: Props = $props();

  let work = $state<PublicWork | AuthorWork | null>(null);
  /** The configured window, published by `/api/v1/meta`; absent on older servers. */
  let abandonAfterMonths = $state<number | undefined>(undefined);
  let error = $state<unknown>(null);
  let loading = $state(true);

  /**
   * M70-02 — reading mode.
   *
   * `chapters` is the default because it is the surface that works with JavaScript switched off: every unit is a
   * real link to a server-rendered page (spec §8.5). `whole` is an enhancement on top of it, and the page says so
   * rather than pretending the two are equivalent.
   */
  let mode = $state<'chapters' | 'whole'>('chapters');
  let whole = $state<WholeWork | null>(null);
  let wholeUnits = $state<{ id: string; title: string; html: string; words: number }[]>([]);
  let wholeLoading = $state(false);
  let wholeError = $state<string | null>(null);

  async function showWholeWork() {
    mode = 'whole';
    if (whole !== null || wholeLoading) return;
    wholeLoading = true;
    wholeError = null;
    try {
      const spans = await fetchWholeWork(workId);
      whole = spans;
      // A unit with no saved revision is a real state; it gets a heading and no body rather than being dropped,
      // because a reader looking for chapter two must find where it would have been.
      const bodies = await Promise.all(
        spans.chapters.map(async (span) => {
          if (span.words === 0) return { id: span.chapter_id, title: span.title, html: '', words: 0 };
          const content = await fetchUnit(workId, span.chapter_id);
          return {
            id: span.chapter_id,
            title: span.title,
            html: content.sanitized_html,
            words: span.words,
          };
        }),
      );
      wholeUnits = bodies;
      const at = new URLSearchParams(window.location.search).get('at');
      if (at) {
        const chapterId = at.slice(0, at.lastIndexOf(':'));
        const target = document.getElementById(`unit-${chapterId}`);
        target?.scrollIntoView();
      }
    } catch (failure) {
      wholeError = failure instanceof ApiError ? failure.message : 'The whole-work view could not be loaded.';
    } finally {
      wholeLoading = false;
    }
  }

  // Paywall state: set when fetchWork returns 403 CONTENT_RESTRICTED.
  let paywall = $state<PublicPricingResponse | null>(null);

  let progress = $state<ProgressView | null>(null);
  let reviews = $state<ReviewView[]>([]);
  let reviewDraft = $state('');
  let reviewPublic = $state(false);
  let reviewError = $state<unknown>(null);

  /**
   * Item 33 of the 100-idea audit -- the similar-works rail.
   *
   * Loaded alongside everything else on the work page, and allowed to fail on its own:
   * the rail is an addition to this page, not the page. A failure leaves it empty, and
   * empty is a state the rail already handles by rendering nothing, so a 500 here costs
   * the reader one recommendation rather than the work they came to read.
   */
  let similar = $state<SurfaceWork[]>([]);
  let similarLoading = $state(true);

  async function loadSimilar() {
    similarLoading = true;
    try {
      similar = await fetchSimilarWorks(workId);
    } catch {
      similar = [];
    } finally {
      similarLoading = false;
    }
  }

  const authorView = $derived(work !== null && isAuthorWork(work) ? (work as AuthorWork) : null);
  const firstUnitId = $derived(work && work.units.length > 0 ? work.units[0].id : null);

  $effect(() => {
    void load();
  });

  async function load() {
    loading = true;
    error = null;
    try {
      work = await fetchWork(workId);
      // A missing or old `/meta` leaves the qualifier off rather than guessing
      // a window the operator may have changed.
      try {
        abandonAfterMonths = (await fetchInstanceMeta()).works?.auto_abandon_after_months;
      } catch {
        abandonAfterMonths = undefined;
      }
      // Public reviews are readable by anyone; a failure here must not hide
      // the work itself.
      try {
        reviews = (await fetchReviews(workId)).items;
      } catch {
        reviews = [];
      }
      if (session.isSignedIn) {
        try {
          progress = await getProgress('work', workId);
        } catch {
          progress = null;
        }
      }
      // Discussion mode: drives the reaction bar + Discuss link visibility.
      try {
        discussionMode = await fetchDiscussionMode(workId);
      } catch {
        discussionMode = null;
      }
      void loadGallery();
      void loadMediaRefs();
      void loadNoteLinks();
      void loadSimilar();
    } catch (failure) {
      // Paywall: a priced work returns 403 CONTENT_RESTRICTED for non-buyers.
      // Fetch public pricing so we can render a buy screen.
      if (failure instanceof ApiError && failure.code === 'CONTENT_RESTRICTED') {
        try {
          paywall = await fetchWorkPricing(workId);
        } catch {
          paywall = null;
        }
      }
      error = failure;
      work = null;
    } finally {
      loading = false;
    }
  }

  async function loadGallery() {
    try {
      const res = await apiFetch<{ items: GalleryItem[] }>(
        `/works/${workId}/gallery`,
      );
      gallery = res.items;
    } catch {
      gallery = null;
    }
  }

  /** Load media references (§32.7.7) — the reader-facing best-link view. */
  async function loadMediaRefs() {
    try {
      const res = await fetchWorkMediaReferences(workId);
      mediaRefs = res.items;
    } catch {
      mediaRefs = null;
    }
  }

  /** Load the links the author's notes carry, and their health (§32.7.4a). */
  async function loadNoteLinks() {
    try {
      noteLinks = await fetchWorkNoteLinks(workId);
    } catch {
      // A monitor that cannot be read is not a reason to fail the page.
      noteLinks = null;
    }
  }

  /** Ask for a fresh check — the author's button, not the reader's. */
  async function recheckNoteLinks() {
    noteLinksBusy = true;
    noteLinksReceipt = null;
    try {
      const result = await recheckWorkNoteLinks(workId);
      noteLinksReceipt =
        result.dead > 0
          ? `Checked ${result.checked}, ${result.dead} no longer answering.`
          : `Checked ${result.checked}, all answering.`;
      await loadNoteLinks();
    } catch {
      noteLinksReceipt = 'That did not work. Try again in a moment.';
    } finally {
      noteLinksBusy = false;
    }
  }

  /** Report a broken link (§32.7.7) — one click, tracked per reference. */
  async function reportMediaBroken(referenceId: string) {
    brokenReportBusy = new Set([...brokenReportBusy, referenceId]);
    try {
      await reportBrokenLink(referenceId);
      brokenReports = new Set([...brokenReports, referenceId]);
    } catch {
      // A failed report is not worth interrupting the page for; the button
      // stays available so a retry is possible.
    } finally {
      const next = new Set(brokenReportBusy);
      next.delete(referenceId);
      brokenReportBusy = next;
    }
  }

  /**
   * Links in the author's notes (§32.7.4a, M45-38). Fetched separately from the work so a work whose
   * notes hold no links renders exactly as before — the section is absent, not empty.
   */
  let noteLinks = $state<WorkNoteLinks | null>(null);
  let noteLinksBusy = $state(false);
  let noteLinksReceipt = $state<string | null>(null);

  let gallery = $state<GalleryItem[] | null>(null);
  /**
   * The host a dead reference pointed at, or null when the stored URL does not parse.
   *
   * A malformed URL is not worth an error in the reader's face: the fallback degrades to the note
   * alone. `display_url` is author-supplied, so it is parsed defensively rather than trusted.
   */
  function hostOf(displayUrl: string): string | null {
    try {
      return new URL(displayUrl).host;
    } catch {
      return null;
    }
  }

  /** Media references from the media-resilience graph (§32.7.7). */
  let mediaRefs = $state<WorkMediaReferenceView[] | null>(null);
  let brokenReports = $state<Set<string>>(new Set());
  let brokenReportBusy = $state<Set<string>>(new Set());
  let reviewReceipt = $state<string | null>(null);
  // Discussion surface state (spec §35): the effective mode for this work.
  let discussionMode = $state<DiscussionModeResponse | null>(null);

  async function publishReview() {
    if (reviewDraft.trim() === '') return;
    reviewError = null;
    reviewReceipt = null;
    try {
      const saved = await upsertReview(workId, { body: reviewDraft, is_public: reviewPublic });
      // The receipt is the only delivery signal the server sends (spec §12.4):
      // posted vs held for review, never the class or the author's settings.
      reviewReceipt = saved.receipt ?? null;
      reviewDraft = '';
      reviewPublic = false;
      reviews = (await fetchReviews(workId)).items;
    } catch (failure) {
      reviewError = failure;
    }
  }
</script>

{#if loading}
  <Skeleton lines={4} label="Loading this work and its chapters" />
{:else if paywall}
  <!-- Paywall (spec §20.9): work exists and is priced, but the reader
       has not purchased it. Show the price and a buy button. -->
  <h1>This work is for purchase</h1>
  <p class="paywall-price">
    {#each paywall.pricing as p (p.currency)}
      {#if p.model === 'purchase'}
        {Math.round(p.price_minor / 100)} {p.currency}
      {/if}
    {/each}
  </p>
  <p>Buy to unlock full access.</p>
  <button
    type="button"
    disabled={!session.isSignedIn}
    onclick={async () => {
      if (!session.isSignedIn) return;
      try {
        await purchaseWork(workId);
        paywall = null;
        void load();
      } catch (failure) {
        error = failure;
      }
    }}
  >
    {#if !session.isSignedIn}
      Sign in to buy
    {:else}
      Buy now
    {/if}
  </button>
{:else if error}
  <h1>Not found</h1>
  <ErrorSummary {error} />
  <p>
    <a href="/" onclick={(event) => handleLinkClick(event, '/')}>Back to the front page</a>
  </p>
{:else if work}
  <!--
    Bound once, as a `const`.

    `work.id` inside an `onclick` closure was an error — "'work' is possibly
    'null'" — because `work` is a `let` binding and TypeScript will not carry a
    narrowing from the surrounding `{#if}` into a callback that might run after
    it changed. The `href` attribute on the same element read it happily, which
    is what made the errors look arbitrary. A `{@const}` is a fresh binding whose
    narrowed type is fixed at the point of declaration, so both readers see it
    the same way.
  -->
  {@const workHref = `/works/${work.id}`}
  {@const editorHref = `/write/${work.id}`}

  {#if authorView}
    <p class="draft-note" role="status">
      {#if authorView.lifecycle === 'published'}
        You contribute to this work, so you see it here along with its editing controls.
      {:else}
        This work is {describeLifecycle(authorView.lifecycle).toLowerCase()}, so only its
        contributors can see it. Others see it once it is published.
      {/if}
      <a href={editorHref} onclick={(event) => handleLinkClick(event, editorHref)}>Edit it</a>
    </p>
  {/if}

  <h1>{work.title.trim() === '' ? 'Untitled' : work.title}</h1>

  <p class="byline">
    {#each (work as PublicWork).authors ?? [] as author, index (author.handle)}
      {#if index > 0}· {/if}<a href={`/pseud/${author.handle}`} onclick={(event) => handleLinkClick(event, `/pseud/${author.handle}`)}>@{author.handle}</a>
    {/each}
  </p>

  {#if work.title.trim() !== '' && work.rating === 'general'}
    <p class="atlas-link"><a href={atlasTitleUrl(work.title)} target="_blank" rel="noopener">Search Atlas for this title</a></p>
  {/if}

  <p class="badges">
    <span>{describeRating(work.rating)}</span>
    <span>{describeVisibility(work.visibility)}</span>
    <span>{describeCompletionWithSource(work.completion, work.completion_source, abandonAfterMonths)}</span>
    {#if work.published_at}<span>Published {work.published_at.slice(0, 10)}</span>{/if}
  </p>

  {#if work.summary.trim() !== ''}
    <p class="summary">{work.summary}</p>
  {/if}

  {#if gallery && gallery.length > 0}
    <h2>Gallery</h2>
    <ul class="gallery">
      {#each gallery as item (item.id)}
        <li>
          <figure>
            {#if item.media_type === 'image'}
              <img src={`/api/v1/media/files/${item.storage_key}`} alt={item.alt_text} loading="lazy" />
            {:else if item.media_type === 'audio'}
              <audio controls src={`/api/v1/media/files/${item.storage_key}`}>
                <track kind="descriptions" label={item.alt_text} />
              </audio>
            {:else}
              <a href={`/api/v1/media/files/${item.storage_key}`} download>{item.alt_text}</a>
            {/if}
            {#if item.alt_text.trim() !== ''}
              <figcaption>{item.alt_text}</figcaption>
            {/if}
          </figure>
        </li>
      {/each}
    </ul>
  {/if}

  {#if noteLinks && noteLinks.count > 0}
    <section class="note-links" data-testid="note-links">
      <h2>Links in the author's notes</h2>
      {#if noteLinks.dead > 0}
        <p class="note-links-warning" role="status" data-testid="note-links-warning">
          {noteLinks.dead === 1
            ? 'One link has stopped answering.'
            : `${noteLinks.dead} links have stopped answering.`}
          The rest of the note is still here.
        </p>
      {/if}
      <ul>
        {#each noteLinks.links as link (link.id)}
          <li class="note-link" class:dead={link.status === 'dead'}>
            <a
              href={link.url}
              target="_blank"
              rel="noopener noreferrer"
              data-testid="note-link"
            >{link.host}</a>
            <span class="note-link-status" data-status={link.status}>
              {#if link.status === 'healthy'}
                answering
              {:else if link.status === 'dead'}
                dead
              {:else if link.status === 'degraded'}
                failing
              {:else}
                not yet checked
              {/if}
            </span>
            {#if link.status === 'dead' && link.failure_reason}
              <span class="note-link-reason">{link.failure_reason}</span>
            {/if}
          </li>
        {/each}
      </ul>
      {#if authorView}
        <button
          type="button"
          class="link-button"
          disabled={noteLinksBusy}
          onclick={() => void recheckNoteLinks()}
        >
          {noteLinksBusy ? 'checking…' : 'check these links now'}
        </button>
      {/if}
      {#if noteLinksReceipt}
        <p class="note" role="status">{noteLinksReceipt}</p>
      {/if}
    </section>
  {/if}

  {#if mediaRefs && mediaRefs.length > 0}
    <h2>Media references</h2>
    <ul class="media-refs">
      {#each mediaRefs as ref (ref.id)}
        <li class="media-ref">
          {#if ref.best_url}
            <a href={ref.best_url} target="_blank" rel="noopener noreferrer">
              <img src={ref.best_url} alt={ref.author_note ?? ''} loading="lazy" />
            </a>
          {:else}
            <!--
              §32.7 last fallback (M45-36): when every link is gone the reader still has to be told
              WHAT is gone. A bare "unavailable" is indistinguishable from a bug — it names no item,
              keeps no author note, and gives the reader nothing to search for. So the fallback keeps
              the note, the kind of media, and the host the link pointed at. It names the host rather
              than showing a dead URL, because a dead URL is a promise the page cannot keep.
            -->
            <div class="media-ref-unavailable" role="status" data-testid="media-ref-unavailable">
              <p>This {ref.context.replace(/_/g, ' ')} is currently unavailable.</p>
              {#if ref.author_note}
                <p class="media-ref-unavailable-note">“{ref.author_note}”</p>
              {/if}
              {#if hostOf(ref.display_url)}
                <p class="media-ref-unavailable-host">
                  It was hosted at <span class="media-ref-host">{hostOf(ref.display_url)}</span>.
                </p>
              {/if}
            </div>
          {/if}
          <div class="media-ref-meta">
            {#if ref.author_note}
              <span class="media-ref-note">{ref.author_note}</span>
            {/if}
            <span class="media-ref-health" class:healthy={ref.healthy_links >= 3} class:warn={ref.healthy_links < 3 && ref.healthy_links > 0} class:dead={ref.healthy_links === 0}>
              {ref.healthy_links}/{ref.total_links} healthy
            </span>
            {#if session.isSignedIn && ref.total_links > 0}
              {#if brokenReports.has(ref.id)}
                <span class="media-ref-reported">reported</span>
              {:else if brokenReportBusy.has(ref.id)}
                <span class="media-ref-reporting">reporting…</span>
              {:else}
                <button type="button" class="link-button" onclick={() => void reportMediaBroken(ref.id)}>
                  report broken
                </button>
              {/if}
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  <!--
    A held resume offer is not offered: the reader would click it and the
    server-rendered reader page would refuse the unit. The rule on this page is
    that it does not offer what the server will refuse.
  -->
  {#if !work.content_withheld && progress && (progress.resolution.kind !== 'no_position' || (progress.resume && progress.resume.state === 'unmeasured'))}
    <ResumePrompt
      workId={workId}
      resolution={progress.resolution}
      firstUnitId={firstUnitId}
      resume={progress.resume}
    />
  {/if}

  <h2>Units</h2>
  {#if work.content_withheld}
    <!--
      `works.gated_metadata_public`: the record is public, the text is not
      (spec §7.7.3's default is inverted for this instance, deliberately). The
      units stay listed with their word counts, because the list is part of the
      record -- but they are not links, because `/units/<id>` would answer 404
      and a 404 with no explanation reads like a broken site.
    -->
    <p class="note withheld" data-testid="content-withheld">
      This work's text is available to readers at trust level 2 or above. Its
      record — title, summary, tags and the unit list below — is public.
    </p>
    <ol class="units">
      {#each work.units as unit (unit.id)}
        <li>
          <span>{unit.title.trim() === '' ? 'Untitled unit' : unit.title}</span>
          <span class="note">{unit.word_count} words</span>
        </li>
      {/each}
    </ol>
  {:else if work.units.length === 0}
    <p class="note">This work has no units.</p>
  {:else}
    <div class="reading-mode" role="group" aria-label="Reading mode">
      <button
        type="button"
        class="mode"
        aria-pressed={mode === 'chapters'}
        onclick={() => (mode = 'chapters')}
        data-testid="mode-chapters"
      >Chapter by chapter</button>
      <button
        type="button"
        class="mode"
        aria-pressed={mode === 'whole'}
        onclick={() => void showWholeWork()}
        data-testid="mode-whole"
      >Entire work</button>
    </div>

    {#if mode === 'whole'}
      {#if wholeLoading}
        <p class="note" data-testid="whole-loading">Loading all {work.units.length} units…</p>
      {:else if wholeError}
        <p class="note" data-testid="whole-error">{wholeError} The chapter list is below.</p>
      {:else}
        <p class="note" data-testid="whole-summary">
          {(whole?.total_words ?? 0).toLocaleString()} words in {work.units.length} units, one document.
        </p>
        <article class="whole">
          {#each wholeUnits as body (body.id)}
            <section id={`unit-${body.id}`} class="whole-unit">
              <h2>{body.title.trim() === '' ? 'Untitled unit' : body.title}</h2>
              {#if body.html === ''}
                <p class="note">This unit has no text yet.</p>
              {:else}
                <!-- `sanitized_html` is markup the SERVER produced from the validated editor document
                     (spec §8.3, ADR 0002), which is the one value on this page that is not escaped. -->
                <div class="prose">{@html body.html}</div>
              {/if}
            </section>
          {/each}
        </article>
      {/if}
      <p class="note">
        <button type="button" class="mode" onclick={() => (mode = 'chapters')}>Back to the chapter list</button>
      </p>
    {:else}
    <ol class="units">
      {#each work.units as unit (unit.id)}
        {@const unitHref = `${workHref}/units/${unit.id}`}
        <li>
          <!--
            A **real link**, and deliberately NOT a client-side navigation. The
            reading surface is server-rendered HTML (spec §8.5): the server
            writes the page, because a reader with JavaScript switched off
            must still be able to read. A `handleLinkClick` here would ask the
            SPA to render the reader instead, and the SPA would fetch the
            content -- which is the thing the server-rendered page exists to
            avoid.
          -->
          <a href={unitHref}>
            {unit.title.trim() === '' ? 'Untitled unit' : unit.title}
          </a>
          <span class="note">{unit.word_count} words</span>
        </li>
      {/each}
    </ol>
    {/if}
  {/if}

  <!-- Discussion surface (spec §35): reaction bar + Discuss link. -->
  {#if discussionMode?.thread_enabled}
    <ReactionBar workId={workId} />
    <QuickReactions workId={workId} />
    <KudosButton workId={workId} />
    <DiscussLink workId={workId} />
  {/if}

  <div id="rate">
    <Rating workId={workId} signedIn={session.isSignedIn} />
  </div>

  <!--
    Reading status (§9.6), deliberately outside the `discussionMode` block above.
    Kudos and the discussion link are public statements about the work, gated by
    whatever the work's owner allowed. A reading status is a note the reader
    keeps for themselves: gating it would mean a reader who set
    `thread_enabled: false` silently loses the ability to record what they have
    read, and with it the reading statistics on their own dashboard.
  -->
  <div id="reading-status">
    <ReadingStatusControl workId={workId} />
  </div>

  <section class="reviews">
    <h2>Reviews</h2>
    {#if reviews.length === 0}
      <p class="note">No public reviews yet. A review stays private until its writer publishes it.</p>
    {:else}
      <ul>
        {#each reviews as review (review.id)}
          <li>
            <p class="review-author">@{review.author_handle}</p>
            {#if review.contains_spoilers}
              <!-- Spoiler reveal is a deliberate click, never automatic (§9.2). -->
              <details>
                <summary>This review mentions spoilers</summary>
                <p>{review.body}</p>
              </details>
            {:else}
              <p>{review.body}</p>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}

    {#if session.isSignedIn}
      <h3>Your review</h3>
      <label for="review-body" class="label">What did you think?</label>
      <textarea id="review-body" rows="3" bind:value={reviewDraft}></textarea>
      <label class="share">
        <input type="checkbox" bind:checked={reviewPublic} />
        Publish this review under @{session.activePseud?.handle ?? 'your pseud'}
      </label>
      {#if reviewError}
        <ErrorSummary error={reviewError} />
      {/if}
      {#if reviewReceipt}
        <p class="note" role="status">{reviewReceipt}</p>
      {/if}
      <button type="button" onclick={publishReview} disabled={reviewDraft.trim() === ''}>
        Save review
      </button>
    {:else}
      <p class="note">Sign in to write a review.</p>
    {/if}
  </section>

  <!--
    Item 11 of the 100-idea audit. The whole server side shipped in M45-21 and nothing
    referenced it; this is the missing half. Placed above the similar-works rail because a
    DNF mark is something the reader records about what they just read, while the rail is
    what they look at afterwards.
  -->
  <DnfPanel workId={workId} signedIn={session.isSignedIn} />

  <!--
    Item 33 of the 100-idea audit: the highest-intent discovery moment on the site. A
    reader has just finished this, and this is the last thing on the page -- so it is
    placed after the review panel and the notes rather than above them, where it would
    push the work's own content down.

    It is a PUBLIC rail (the server counts only public rows), so it renders signed out
    too, and it is allowed to be empty: the component renders nothing in that case.
  -->
  <SimilarWorksRail
    works={similar}
    loading={similarLoading}
    subjectTitle={work.title}
  />

  {#if session.isSignedIn}
    <NotePanel subjectType="work" subjectId={workId} signedIn={session.isSignedIn} />
  {/if}
{/if}

<style>
  .byline {
    font-size: var(--text-lg);
  }

  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .summary {
    max-width: 62ch;
  }

  .draft-note {
    background: var(--color-surface);
    border: var(--border-width) solid var(--color-accent);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    font-size: var(--text-sm);
  }

  .reading-mode {
    display: flex;
    gap: var(--space-2, 0.5rem);
    margin-block-end: var(--space-3, 0.75rem);
  }
  .mode {
    padding: 0.25rem 0.6rem;
    border: 1px solid var(--color-border, #ccc);
    border-radius: var(--radius-2, 4px);
    background: transparent;
    cursor: pointer;
  }
  .mode[aria-pressed='true'] {
    border-color: var(--color-accent, #555);
    font-weight: 600;
  }
  .whole-unit {
    margin-block-end: var(--space-6, 2rem);
  }
  .whole-unit h2 {
    margin-block-end: var(--space-2, 0.5rem);
  }
  .units {
    padding-left: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .reviews ul {
    list-style: none;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .reviews li {
    border-left: 2px solid var(--color-border);
    padding-left: var(--space-3);
  }

  .review-author {
    color: var(--color-muted);
    font-size: var(--text-sm);
    margin: 0 0 var(--space-1);
  }

  .reviews textarea {
    width: 100%;
    max-width: 60ch;
    font: inherit;
    color: var(--color-text);
    background: var(--color-bg);
    border: var(--border-width) solid var(--color-border-strong);
    border-radius: var(--radius-sm);
    padding: var(--space-2);
  }

  .label {
    display: block;
    margin: var(--space-3) 0 var(--space-1);
  }

  .share {
    display: block;
    font-size: var(--text-sm);
    margin: var(--space-2) 0;
  }

  .note {
    color: var(--color-muted);
    font-size: var(--text-sm);
  }

  .gallery {
    list-style: none;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: var(--space-3);
    margin: var(--space-4) 0;
  }

  .gallery figure {
    margin: 0;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    overflow: hidden;
  }

  .media-refs {
    list-style: none;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .media-ref {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .media-ref img {
    max-width: 100%;
    border-radius: var(--radius-sm);
  }

  .media-ref-unavailable {
    padding: var(--space-4);
    background: var(--color-bg-subtle);
    border-radius: var(--radius-sm);
    color: var(--color-muted);
    text-align: center;
  }

  .media-ref-unavailable p {
    margin: 0;
  }

  .media-ref-unavailable-note {
    margin-top: var(--space-2) !important;
    color: var(--color-text);
    font-style: italic;
  }

  .media-ref-unavailable-host {
    margin-top: var(--space-1) !important;
    font-size: var(--text-sm);
  }

  .media-ref-host {
    font-family: var(--font-mono);
  }

  .media-ref-meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    align-items: center;
    font-size: var(--text-sm);
  }

  .media-ref-health.healthy {
    color: var(--color-success);
  }

  .media-ref-health.warn {
    color: var(--color-warning);
  }

  .media-ref-health.dead {
    color: var(--color-danger);
  }

  .media-ref-reported,
  .media-ref-reporting {
    color: var(--color-muted);
  }

  /* Note links (M45-38). Deliberately quiet: a dead note link is a note the reader should read
     anyway, so the warning names it without turning the page into an alert. */
  .note-links ul {
    list-style: none;
    padding: 0;
    margin: 0 0 0.5rem;
  }

  .note-link {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: baseline;
    padding: 0.25rem 0;
  }

  .note-link-status {
    font-size: 0.85em;
    color: var(--color-muted);
  }

  .note-link-status[data-status='healthy'] {
    color: var(--color-success);
  }

  .note-link-status[data-status='dead'] {
    color: var(--color-danger);
  }

  .note-link.dead a {
    text-decoration: line-through;
  }

  .note-link-reason {
    font-size: 0.85em;
    color: var(--color-muted);
  }

  .note-links-warning {
    color: var(--color-warning);
  }

  .gallery img {
    width: 100%;
    height: 200px;
    object-fit: cover;
  }

  .gallery audio {
    width: 100%;
    padding: var(--space-2);
  }

  .gallery figcaption {
    padding: var(--space-2);
    font-size: var(--text-sm);
    color: var(--color-muted);
    background: var(--color-surface);
  }

  .paywall-price {
    font-size: var(--text-xl);
    font-weight: bold;
    color: var(--color-text);
  }
.atlas-link { margin: 0.5rem 0; }
</style>
