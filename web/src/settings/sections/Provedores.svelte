<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { t } from '../../lib/page-texts'
  import { settingsHref } from '../../lib/route'
  import LinkRow from '../../ui/LinkRow.svelte'
  import AccountsCard from '../AccountsCard.svelte'
  import DefaultsCard from '../general/DefaultsCard.svelte'
  import { connectorsStand, groupLooks, showsGroup } from '../groups'
  import ServicesCard from '../ServicesCard.svelte'
  import SpendLimitCard from '../SpendLimitCard.svelte'
  import TightCard from '../TightCard.svelte'
  import ToolsCard from '../ToolsCard.svelte'
  import type { Part } from './part'

  let { workspace, settings, general, wanted }: Part = $props()

  const app = useApp()
  const stand = $derived(connectorsStand(settings.connectors))
</script>

{#if showsGroup(app, 'modelos', wanted)}<AccountsCard {settings} wanted={wanted === 'modelos'} />{/if}
{#if showsGroup(app, 'limite', wanted)}
  <SpendLimitCard
    limit={settings.limitUsd}
    dayLimit={settings.dayLimitUsd}
    used={workspace.spend?.usedUsd ?? 0}
    estimated={workspace.spend?.estimated}
    wanted={wanted === 'limite'}
  />
  <TightCard {settings} {workspace} />
{/if}
{#if showsGroup(app, 'servicos', wanted)}<ServicesCard providers={settings.providers} wanted={wanted === 'servicos'} />{/if}
{#if showsGroup(app, 'ferramentas', wanted)}<ToolsCard wanted={wanted === 'ferramentas'} />{/if}
{#if showsGroup(app, 'conectores', wanted)}
  <!-- The connectors are kept in the store: this leads there. -->
  <div class="flex-none rounded-3xl surface">
    <LinkRow href={settingsHref('conectores')} {...groupLooks.conectores} title={t.settingsPage.groups.conectores} note={stand.note} count={stand.broken} />
  </div>
{/if}
{#if app.advanced && general.now?.defaults}<DefaultsCard {general} defaults={general.now.defaults} {workspace} />{/if}
