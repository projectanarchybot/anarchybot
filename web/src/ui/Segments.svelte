<script lang="ts">
  /** One bar for each step, `lit` where it was reached. */
  type Props = { lit: boolean[]; tone?: string; height?: string }
  let { lit, tone = 'bg-green', height = 'h-1.5' }: Props = $props()
</script>

<!-- How far it went is also written beside it, or in the card that holds it. -->
<div class="flex gap-[3px]" aria-hidden="true">
  {#each lit as reached, index (index)}
    <span class={[height, 'flex-1 rounded-full', reached ? tone : 'bg-line']}></span>
  {/each}
</div>
