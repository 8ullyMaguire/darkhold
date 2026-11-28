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
