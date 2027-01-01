<script lang="ts">
  import { onMount } from 'svelte'
  import AnywhereCard from '../../anywhere/AnywhereCard.svelte'
  import ServersCard from '../../anywhere/ServersCard.svelte'
  import AloneCard from '../../care/AloneCard.svelte'
  import AppsCard from '../../care/AppsCard.svelte'
  import CheckupCard from '../../care/CheckupCard.svelte'
  import HappenedWindow from '../../care/HappenedWindow.svelte'
  import { useLooked } from '../../care/looked.svelte'
  import RemoveWindow from '../../care/RemoveWindow.svelte'
  import ServerCard from '../../care/ServerCard.svelte'
  import SpaceCard from '../../care/SpaceCard.svelte'
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { oneDecimal } from '../../lib/format'
  import { fileSize } from '../../lib/page-format'
  import { t } from '../../lib/page-texts'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Icon from '../../ui/Icon.svelte'
  import { more } from '../../ui/moreIcons'
  import BackupCard from '../BackupCard.svelte'
  import CardRow from '../CardRow.svelte'
  import CopiesCard from '../CopiesCard.svelte'
  import ProgramCard from '../general/ProgramCard.svelte'
  import ServerNameCard from '../general/ServerNameCard.svelte'
  import TimeCard from '../general/TimeCard.svelte'
  import { showsGroup } from '../groups'
  import ItemRow from '../ItemRow.svelte'
  import LeavingCard from '../LeavingCard.svelte'
  import ReportsCard from '../ReportsCard.svelte'
  import TerminalCard from '../TerminalCard.svelte'
  import Columns from './Columns.svelte'
  import type { Part } from './part'

  let { settings, general, wanted }: Part = $props()

  const app = useApp()
  const looked = useLooked()
  const asking = new Asking()
  const words = $derived(t.settingsPage.server)
  // What the rows say of the disk and of how the server is.
  onMount(() => {
    if (app.owns) void asking.run(() => Promise.all([looked.check(), looked.measure()]))
  })

  const space = $derived(looked.space)
  const found = $derived(looked.checkup)
  const paused = $derived(app.workspace?.botsPaused === true)
  const zone = $derived(general.now?.time.fixed?.replaceAll('_', ' ') ?? words.automatic)
  let opened = $state<'happened' | 'remove'>()

  const pause = () => void asking.run(async () => (general.now = await app.ask({ type: 'setBotsPaused', paused: !paused })))
</script>

<Columns>
  {#snippet first()}
    {#if app.manages}<ServerNameCard />{/if}
    {#if general.now?.program || general.now?.map}
      <ProgramCard {general} program={general.now.program} map={general.now.map} />
    {/if}
    {#if app.owns}
      <div class="card flex-none rounded-3xl! p-5!">
        {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
        <ul class="flex flex-col gap-3">
          <CardRow name="espaco" title={words.storage} button={words.free} detail={space ? words.used(oneDecimal.format(space.used / 1e9), fileSize(space.total)) : t.settingsPage.loading}>
            {#snippet card()}<SpaceCard />{/snippet}
          </CardRow>
          {#if general.now}
            {const time = $derived(general.now!.time)}
            <CardRow name="horario" title={words.zone} button={t.settingsPage.change} detail={zone}>
              {#snippet card()}<TimeCard {general} {time} />{/snippet}
            </CardRow>
          {/if}
          <CardRow name="certo" title={words.diagnosis} button={t.care.checkup.check} detail={found ? (found.problems.length === 0 ? t.care.server.fine : t.care.server.attention) : t.settingsPage.loading}>
            {#snippet card()}<CheckupCard />{/snippet}
          </CardRow>
          <ItemRow title={words.pause} detail={paused ? t.care.server.pausedHelp : t.care.server.pauseHelp} wrap wholeTitle>
            {#snippet end()}
              <Button class="h-10 flex-none px-4 max-mid:h-11" aria-busy={asking.busy} aria-label={paused ? words.resumeNamed : words.pause} onclick={pause}>
                {paused ? words.resume : words.pauseShort}
              </Button>
            {/snippet}
          </ItemRow>
        </ul>
      </div>
    {/if}
  {/snippet}
  {#snippet second()}
    {#if showsGroup(app, 'backup', wanted)}<BackupCard backup={settings.backup} wanted={wanted === 'backup'} />{/if}
    {#if app.owns}
      <div class="card flex-none rounded-3xl! p-5!">
        <ul class="flex flex-col gap-3">
          <CardRow name="fora" title={t.settingsPage.groups.fora} detail={words.outside}>
            {#snippet card()}<CopiesCard />{/snippet}
          </CardRow>
          <CardRow name="antigas" title={t.settingsPage.groups.antigas} detail={words.old}>
            {#snippet card()}<LeavingCard />{/snippet}
          </CardRow>
          <CardRow name="outrosApps" title={words.apps} detail={words.appsNote}>
            {#snippet card()}<AppsCard />{/snippet}
          </CardRow>
          <ItemRow title={words.history} detail={words.historyNote} wrap wholeTitle onopen={() => (opened = 'happened')}>
            {#snippet end()}<Icon name={more.chevronRight} size={20} class="flex-none text-muted" />{/snippet}
          </ItemRow>
          <ItemRow title={words.remove} detail={words.removeNote} wrap wholeTitle>
            {#snippet end()}
              <Button look="danger" class="h-10 flex-none px-4 max-mid:h-11" aria-label={t.care.removing.open} onclick={() => (opened = 'remove')}>{words.removeShort}</Button>
            {/snippet}
          </ItemRow>
        </ul>
      </div>
    {/if}
    <!-- What the server also has, each behind a row of its own. -->
    {#if app.owns || app.manages || showsGroup(app, 'lugar', wanted)}
      <div class="card flex-none rounded-3xl! p-5!">
        <ul class="flex flex-col gap-3">
          {#if app.owns}
            <CardRow name="tudo" title={words.status} detail={words.statusNote}>
              {#snippet card()}<ServerCard {general} />{/snippet}
            </CardRow>
            <CardRow name="sozinho" title={t.settingsPage.groups.sozinho} detail={words.aloneNote}>
              {#snippet card()}<AloneCard {general} />{/snippet}
            </CardRow>
          {/if}
          {#if showsGroup(app, 'lugar', wanted)}
            <CardRow name="lugar" asked={wanted === 'lugar'} title={t.settingsPage.groups.lugar} detail={t.places.note}>
              {#snippet card()}<AnywhereCard wanted={wanted === 'lugar'} />{/snippet}
            </CardRow>
          {/if}
          {#if app.owns}
            <CardRow name="servidores" title={t.settingsPage.groups.servidores} detail={words.servers}>
              {#snippet card()}<ServersCard />{/snippet}
            </CardRow>
            {#if app.advanced}
              <CardRow name="terminal" title={t.settingsPage.groups.terminal} detail={words.terminalNote}>
                {#snippet card()}<TerminalCard terminal={settings.terminal} />{/snippet}
              </CardRow>
            {/if}
          {/if}
          {#if app.manages}
            <CardRow name="denuncias" title={t.settingsPage.groups.denuncias} detail={words.reports}>
              {#snippet card()}<ReportsCard />{/snippet}
            </CardRow>
          {/if}
        </ul>
      </div>
    {/if}
  {/snippet}
</Columns>

{#if opened === 'happened'}
  <HappenedWindow onclose={() => (opened = undefined)} />
{:else if opened === 'remove'}
  <RemoveWindow onclose={() => (opened = undefined)} />
{/if}
