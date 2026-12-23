<script lang="ts">
  import type { Snippet } from 'svelte'

  /** `first` is the one that has waited the longest, drawn to be answered before the others. */
  type Props = { labelledby: string; first: boolean; children: Snippet }
  let { labelledby, first, children }: Props = $props()
</script>

<!-- What waits for the person, answered where it is. -->
<article class={['card', first && 'first']} aria-labelledby={labelledby}>{@render children()}</article>

<style>
  .card {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 14px;
    padding: 18px;
    border: 1px solid var(--line);
    border-radius: 24px;
    background: var(--panel);
  }

  .first {
    border: 1.5px solid var(--orange);
    box-shadow: 0 10px 28px #f060101f;
  }

  @media (width < 820px) {
    .card {
      gap: 12px;
      padding: 16px;
      border-radius: 22px;
    }
  }
</style>
