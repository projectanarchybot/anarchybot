<script lang="ts">
  import { now as clock } from '../../lib/clock.svelte'
  import { dayAndTime } from '../../lib/page-format'
  import { t } from '../../lib/page-texts'
  import type { UsageMap } from '../../lib/protocol'
  import Icon from '../../ui/Icon.svelte'
  import IconTile from '../../ui/IconTile.svelte'
  import { more } from '../../ui/moreIcons'
  import Switch from '../../ui/Switch.svelte'
  import ItemRow from '../ItemRow.svelte'
  import type { GeneralSettings } from './general.svelte'
  import Rule from './Rule.svelte'
  import UsageMapDialog from './UsageMapDialog.svelte'

  type Props = { general: GeneralSettings; map: UsageMap }
  let { general, map }: Props = $props()

  let seeing = $state(false)
  const detail = $derived.by(() => {
    if (!map.on) return t.usageMap.off
    return map.sentAt === undefined ? t.usageMap.help : t.usageMap.last(dayAndTime(map.sentAt, clock()))
  })
</script>

<ItemRow title={t.usageMap.name} {detail} wrap>
  {#snippet start()}<IconTile icon="globe" tone="pink" />{/snippet}
  {#snippet end()}<Switch aria-label={t.usageMap.name} bind:checked={() => map.on, (on) => void general.change({ type: 'setUsageMap', on })} />{/snippet}
</ItemRow>
<!-- Off, nothing goes, and there is nothing to see. -->
{#if map.on}
  <Rule />
  <li>
    <button type="button" class="flex min-h-12 w-full items-center gap-2.5 rounded-lg text-left" onclick={() => (seeing = true)}>
      <IconTile icon={more.eye} tone="blue" />
      <span class="min-w-0 flex-1">
        <span class="block leading-5 font-medium">{t.usageMap.see}</span>
        <span class="block text-13 leading-[18px] text-muted">{t.usageMap.seeHelp}</span>
      </span>
      <Icon name={more.chevronRight} class="text-muted" />
    </button>
  </li>
{/if}

{#if seeing}
  <UsageMapDialog next={map.next} onclose={() => (seeing = false)} />
{/if}
