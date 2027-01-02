<script lang="ts">
  import { onMount } from 'svelte'
  import AnywhereCard from '../../anywhere/AnywhereCard.svelte'
  import ServersCard from '../../anywhere/ServersCard.svelte'
  import AloneCard from '../../care/AloneCard.svelte'
  import AppsCard from '../../care/AppsCard.svelte'
  import CheckupCard from '../../care/CheckupCard.svelte'
  import { momentSaid } from '../../care/DayHourFields.svelte'
  import HappenedWindow from '../../care/HappenedWindow.svelte'
  import { useLooked } from '../../care/looked.svelte'
  import RemoveWindow from '../../care/RemoveWindow.svelte'
  import ServerCard from '../../care/ServerCard.svelte'
  import SpaceCard from '../../care/SpaceCard.svelte'
  import { narrow, useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { now } from '../../lib/clock.svelte'
  import { oneDecimal } from '../../lib/format'
  import { latest } from '../../lib/latest.svelte'
  import { fileSize } from '../../lib/page-format'
  import { t } from '../../lib/page-texts'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Icon from '../../ui/Icon.svelte'
  import { more } from '../../ui/moreIcons'
  import BackupCard from '../BackupCard.svelte'
  import CardRow from '../CardRow.svelte'
  import ProgramCard from '../general/ProgramCard.svelte'
  import ServerHead from '../general/ServerHead.svelte'
  import TimeCard from '../general/TimeCard.svelte'
  import { placeOfZone } from '../general/zone'
  import { showsGroup } from '../groups'
  import ItemRow from '../ItemRow.svelte'
  import LeavingCard from '../LeavingCard.svelte'
  import ReportsCard from '../ReportsCard.svelte'
  import RowsCard from '../RowsCard.svelte'
  import TerminalCard from '../TerminalCard.svelte'
  import Columns from './Columns.svelte'
  import type { Part } from './part'

  let { settings, general, wanted }: Part = $props()

  /** The cards behind "Mais opções", whose addresses open it. */
  const BEHIND_MORE = ['tudo', 'sozinho', 'lugar', 'servidores', 'terminal', 'denuncias'] as const

  const app = useApp()
  const looked = useLooked()
  const asking = new Asking()
  const words = $derived(t.settingsPage.server)
  // What the rows say of the disk and of how the server is.
  onMount(() => {
    if (app.owns) void asking.run(() => Promise.all([looked.check(), looked.measure()]))
  })

  // What two rows say, asked again when the window of either closes.
  let seen = $state(0)
  const leaving = latest(() => {
    void seen
    return app.owns ? () => app.ask({ type: 'leaving' }) : undefined
  })
  const keys = latest(() => {
    void seen
    return app.owns ? () => app.ask({ type: 'appKeys' }) : undefined
  })
  const old = $derived.by(() => {
    if (!leaving.value) return t.settingsPage.loading
    const { months } = leaving.value
    return months === undefined ? words.kept : `${words.old}: ${t.leaving.months[months as keyof typeof t.leaving.months]}`
  })
  const apps = $derived.by(() => {
    const count = keys.value?.keys.length
    if (count === undefined) return t.settingsPage.loading
    return count === 0 ? words.appsNone : words.appsCount(count)
  })

  const space = $derived(looked.space)
  const found = $derived(looked.checkup)
  const paused = $derived(app.workspace?.botsPaused === true)
  const zone = $derived(general.now?.time.fixed?.replaceAll('_', ' ') ?? `${words.automatic}, ${placeOfZone(t.language, general.now?.time.zone, now())}`)
  const disk = $derived.by(() => {
    if (!space) return t.settingsPage.loading
    const used = oneDecimal.format(space.used / 1e9)
    return narrow.current ? `${used} ${t.outOf(fileSize(space.total))}` : words.used(used, fileSize(space.total))
  })
  const checked = $derived.by(() => {
    if (!found) return t.settingsPage.loading
    return found.problems.length === 0 ? words.checkedToday : t.care.server.attention
  })
  const backedUp = $derived(settings.backup.at === undefined ? t.backup.none : momentSaid(settings.backup.at))
  let opened = $state<'happened' | 'remove'>()

  const pause = () => void asking.run(async () => (general.now = await app.ask({ type: 'setBotsPaused', paused: !paused })))
</script>

{#snippet program()}
  {#if general.now?.program || general.now?.map}
    <ProgramCard {general} program={general.now.program} map={general.now.map} />
  {/if}
{/snippet}

<!-- On a phone these rows only lead to their windows. -->
{#snippet diskRows()}
  <CardRow names={['espaco']} title={words.storage} detail={disk} button={narrow.current ? undefined : words.free}>
    {#snippet card()}<SpaceCard />{/snippet}
  </CardRow>
  {#if general.now}
    {const time = $derived(general.now!.time)}
    <CardRow names={['horario']} title={words.zone} detail={zone} button={narrow.current ? undefined : t.settingsPage.change}>
      {#snippet card()}<TimeCard {general} {time} />{/snippet}
    </CardRow>
  {/if}
  <CardRow names={['certo']} title={words.diagnosis} detail={checked} button={narrow.current ? undefined : t.care.checkup.check}>
    {#snippet card()}<CheckupCard />{/snippet}
  </CardRow>
{/snippet}

{#snippet pauseRow()}
  <ItemRow title={words.pause} detail={paused ? t.care.server.pausedHelp : words.pauseNote} wrap wholeTitle>
    {#snippet end()}
      <Button class="h-11 flex-none px-4" aria-busy={asking.busy} aria-label={paused ? words.resumeNamed : words.pause} onclick={pause}>
        {paused ? words.resume : words.pauseShort}
      </Button>
    {/snippet}
  </ItemRow>
{/snippet}

<!-- What the server also has, behind one row. -->
{#snippet moreRows()}
  <RowsCard label={words.more}>
    <CardRow names={['tudo']} title={words.status} detail={words.statusNote}>
      {#snippet card()}<ServerCard {general} />{/snippet}
    </CardRow>
    <CardRow names={['sozinho']} title={t.settingsPage.groups.sozinho} detail={words.aloneNote}>
      {#snippet card()}<AloneCard {general} />{/snippet}
    </CardRow>
    {#if showsGroup(app, 'lugar', wanted)}
      <CardRow names={['lugar']} asked={wanted === 'lugar'} title={t.settingsPage.groups.lugar} detail={t.places.note}>
        {#snippet card()}<AnywhereCard wanted={wanted === 'lugar'} />{/snippet}
      </CardRow>
    {/if}
    <CardRow names={['servidores']} title={t.settingsPage.groups.servidores} detail={words.servers}>
      {#snippet card()}<ServersCard />{/snippet}
    </CardRow>
    {#if app.advanced}
      <CardRow names={['terminal']} title={t.settingsPage.groups.terminal} detail={words.terminalNote}>
        {#snippet card()}<TerminalCard terminal={settings.terminal} />{/snippet}
      </CardRow>
    {/if}
    {#if app.manages}{@render reportsRow()}{/if}
  </RowsCard>
{/snippet}

{#snippet reportsRow()}
  <CardRow names={['denuncias']} title={t.settingsPage.groups.denuncias} detail={words.reports}>
    {#snippet card()}<ReportsCard />{/snippet}
  </CardRow>
{/snippet}

{#snippet olderRows()}
  <CardRow names={['antigas']} title={t.settingsPage.groups.antigas} detail={old} onclose={() => seen++}>
    {#snippet card()}<LeavingCard />{/snippet}
  </CardRow>
  <CardRow names={['outrosApps']} title={words.apps} detail={apps} onclose={() => seen++}>
    {#snippet card()}<AppsCard />{/snippet}
  </CardRow>
  <ItemRow title={words.history} detail={words.historyNote} wrap wholeTitle onopen={() => (opened = 'happened')}>
    {#snippet end()}<Icon name={more.chevronRight} size={18} class="flex-none text-muted" />{/snippet}
  </ItemRow>
  <ItemRow title={words.remove} detail={words.removeNote} wrap wholeTitle>
    {#snippet end()}
      <Button look="danger" class="h-11 flex-none px-4" aria-label={t.care.removing.open} onclick={() => (opened = 'remove')}>{words.removeShort}</Button>
    {/snippet}
  </ItemRow>
  <CardRow names={BEHIND_MORE} asked={wanted === 'lugar'} title={words.more} detail={words.moreNote}>
    {#snippet card()}{@render moreRows()}{/snippet}
  </CardRow>
{/snippet}

{#snippet failed()}
  {#if asking.failure}<div class="pb-3"><Alert>{asking.failure}</Alert></div>{/if}
{/snippet}

{#if app.manages}<ServerHead />{/if}

{#if narrow.current}
  {@render program()}
  {#if app.owns}
    <RowsCard label={words.storage} after={failed}>
      <CardRow names={['backup', 'fora']} asked={wanted === 'backup'} title={t.settingsPage.groups.backup} detail={backedUp}>
        {#snippet card()}<BackupCard backup={settings.backup} wanted={wanted === 'backup'} />{/snippet}
      </CardRow>
      {@render diskRows()}
      <CardRow
        names={['antigas', 'outrosApps', ...BEHIND_MORE]}
        asked={wanted === 'lugar'}
        title={words.rest}
        detail={paused ? t.care.server.pausedHelp : ''}
      >
        {#snippet card()}
          <RowsCard label={words.rest} after={failed}>
            {@render pauseRow()}
            {@render olderRows()}
          </RowsCard>
        {/snippet}
      </CardRow>
    </RowsCard>
  {:else if showsGroup(app, 'backup', wanted)}
    <BackupCard backup={settings.backup} wanted={wanted === 'backup'} />
  {/if}
{:else}
  <Columns>
    {#snippet first()}
      {@render program()}
      {#if app.owns}
        <RowsCard label={words.storage} after={failed}>
          {@render diskRows()}
          {@render pauseRow()}
        </RowsCard>
      {/if}
    {/snippet}
    {#snippet second()}
      {#if showsGroup(app, 'backup', wanted)}<BackupCard backup={settings.backup} wanted={wanted === 'backup'} />{/if}
      {#if app.owns}
        <RowsCard label={words.rest}>{@render olderRows()}</RowsCard>
      {/if}
    {/snippet}
  </Columns>
{/if}

{#if app.manages && !app.owns}
  <RowsCard label={words.more}>{@render reportsRow()}</RowsCard>
{/if}

{#if opened === 'happened'}
  <HappenedWindow onclose={() => (opened = undefined)} />
{:else if opened === 'remove'}
  <RemoveWindow onclose={() => (opened = undefined)} />
{/if}
