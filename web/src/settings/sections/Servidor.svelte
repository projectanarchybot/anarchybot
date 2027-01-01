<script lang="ts">
  import AnywhereCard from '../../anywhere/AnywhereCard.svelte'
  import ServersCard from '../../anywhere/ServersCard.svelte'
  import AloneCard from '../../care/AloneCard.svelte'
  import AppsCard from '../../care/AppsCard.svelte'
  import CheckupCard from '../../care/CheckupCard.svelte'
  import ServerCard from '../../care/ServerCard.svelte'
  import SpaceCard from '../../care/SpaceCard.svelte'
  import { useApp } from '../../lib/app.svelte'
  import BackupCard from '../BackupCard.svelte'
  import CopiesCard from '../CopiesCard.svelte'
  import ProgramCard from '../general/ProgramCard.svelte'
  import ServerNameCard from '../general/ServerNameCard.svelte'
  import TimeCard from '../general/TimeCard.svelte'
  import { showsGroup } from '../groups'
  import LeavingCard from '../LeavingCard.svelte'
  import ReportsCard from '../ReportsCard.svelte'
  import TerminalCard from '../TerminalCard.svelte'
  import Columns from './Columns.svelte'
  import type { Part } from './part'

  let { settings, general, wanted }: Part = $props()

  const app = useApp()
</script>

<Columns>
  {#snippet first()}
    {#if app.manages}<ServerNameCard />{/if}
    {#if general.now?.program || general.now?.map}
      <ProgramCard {general} program={general.now.program} map={general.now.map} />
    {/if}
    {#if app.owns}
      <ServerCard {general} />
      <AloneCard {general} />
      <SpaceCard />
      {#if general.now}<TimeCard {general} time={general.now.time} />{/if}
      {#if app.advanced}<TerminalCard terminal={settings.terminal} />{/if}
      <CheckupCard />
    {/if}
  {/snippet}
  {#snippet second()}
    {#if showsGroup(app, 'backup', wanted)}<BackupCard backup={settings.backup} wanted={wanted === 'backup'} />{/if}
    {#if app.owns}
      <CopiesCard />
      <LeavingCard />
    {/if}
    {#if showsGroup(app, 'lugar', wanted)}<AnywhereCard wanted={wanted === 'lugar'} />{/if}
    {#if app.owns}
      <ServersCard />
      <AppsCard />
    {/if}
    {#if app.manages}<ReportsCard />{/if}
  {/snippet}
</Columns>
