<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { fileSize, seenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Lending } from '../lib/protocol'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import type { Accounting } from './accounting.svelte'
  import PlaceRow from './PlaceRow.svelte'

  type Props = { lending: Lending; accounting: Accounting }
  let { lending, accounting }: Props = $props()

  const help = $derived(lending.on ? t.places.lendingMonth(fileSize(lending.bytes), fileSize(lending.limit)) : t.places.lendingHelp)
</script>

<SwitchLine name={t.places.lending} {help} largerHelp get={() => lending.on} set={(on) => void accounting.ask({ type: 'setLending', on })} />
{#if lending.used.length > 0}
  <ul class="flex flex-col gap-3">
    {#each lending.used as one (one)}
      <PlaceRow title={one.name} detail="{seenAt(one.lastAt, now())} · {fileSize(one.bytes)}">
        {#snippet start()}<IconTile icon={more.server} tone="orange" />{/snippet}
      </PlaceRow>
    {/each}
  </ul>
{/if}
