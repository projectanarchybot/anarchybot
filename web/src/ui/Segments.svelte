<script lang="ts">
  /** One bar for each step, `lit` where it was reached. */
  type Props = { lit: boolean[]; tone?: string }
  let { lit, tone = 'bg-green' }: Props = $props()
</script>

<!-- How far it went is also written beside it, or in the card that holds it. -->
<div class="flex gap-[3px]" aria-hidden="true">
  {#each lit as reached, index (index)}
    <span class={['h-1.5 flex-1 rounded-full', reached ? tone : 'bg-line']}></span>
  {/each}
</div>
