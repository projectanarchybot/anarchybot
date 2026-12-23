<script lang="ts">
  import PlaceRow from './PlaceRow.svelte'

  /** `from` is the number of the first. */
  type Props = { steps: readonly (readonly string[])[]; from?: number }
  let { steps, from = 1 }: Props = $props()
</script>

<ol class="flex flex-col gap-3" start={from}>
  {#each steps as [title = '', detail = ''], at (title)}
    <PlaceRow {title} {detail}>
      {#snippet start()}
        <span class="flex size-9 flex-none items-center justify-center rounded-xl bg-blue-soft text-15 font-semibold text-blue-ink tabular-nums" aria-hidden="true">
          {from + at}
        </span>
      {/snippet}
    </PlaceRow>
  {/each}
</ol>
