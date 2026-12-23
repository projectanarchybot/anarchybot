<script lang="ts">
  import { timeOfDay } from '../lib/format'
  import type { Trip } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'

  /** Where a piece went to a side subject, and where what it found came back. */
  let { trips }: { trips: Trip[] } = $props()
</script>

{#each trips as trip (trip.kind + trip.conversationId + trip.at)}
  {const left = $derived(trip.kind === 'left')}
  <div class="flex min-h-15 items-center gap-3 rounded-[18px] bg-field px-3.5 py-2">
    <IconTile icon={left ? more.gitBranch : more.cornerDownLeft} tone={left ? 'violet' : 'green'} />
    <p class="min-w-0 flex-1">
      <span class="block truncate font-semibold">{left ? trip.title : t.conversing.returned(trip.title)}</span>
      <span class="block truncate text-13 text-muted">{left ? t.conversing.left(timeOfDay(trip.at)) : trip.summary}</span>
    </p>
    <a class="flex h-11 flex-none items-center rounded-full px-4 font-medium surface" href={conversationHref(trip.conversationId)}>
      {left ? t.conversing.open : t.conversing.see}
    </a>
  </div>
{/each}
