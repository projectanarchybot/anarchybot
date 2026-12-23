<script lang="ts">
  import { SIGNS, type Reaction } from '../lib/protocol'
  import { t } from '../lib/page-texts'

  /** The signs a message was given, each once with how many gave it. */
  let { reactions }: { reactions: Reaction[] } = $props()

  const counted = $derived(
    SIGNS.map((sign) => ({ sign, count: reactions.filter((one) => one.sign === sign).length })).filter((one) => one.count > 0),
  )
</script>

<ul class="flex gap-1.5">
  {#each counted as { sign, count } (sign)}
    <li class="flex h-7 items-center rounded-full bg-field px-2.5 font-emoji text-13 tabular-nums">{t.conversing.given(sign, count)}</li>
  {/each}
</ul>
