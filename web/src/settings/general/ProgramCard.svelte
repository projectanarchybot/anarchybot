<script lang="ts">
  import { computerSaid } from '../../lib/computer'
  import { onMount } from 'svelte'
  import BotsFolderDialog from './BotsFolderDialog.svelte'
  import ComputerSwitch from './ComputerSwitch.svelte'
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { now as clock } from '../../lib/clock.svelte'
  import { capitalized, dayAndTime } from '../../lib/page-format'
  import { t } from '../../lib/page-texts'
  import type { Opening, ProgramState, Upkeep, UsageMap } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Segmented from '../../ui/Segmented.svelte'
  import TitledModal from '../../ui/TitledModal.svelte'
  import ItemRow from '../ItemRow.svelte'
  import RowsCard from '../RowsCard.svelte'
  import ChangesDialog from './ChangesDialog.svelte'
  import { newer, type GeneralSettings } from './general.svelte'
  import RestartDialog from './RestartDialog.svelte'
  import Rule from './Rule.svelte'
  import SwitchRow from './SwitchRow.svelte'
  import UpdatesDialog from './UpdatesDialog.svelte'
  import UsageMapRows from './UsageMapRows.svelte'

  /** Without the program, for who only takes care of what the server says of itself. */
  type Props = { general: GeneralSettings; program?: ProgramState; map?: UsageMap }
  let { general, program, map }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const words = $derived(t.preparing.care)

  let asking = $state(false)
  /** What the preparing of the server asked about, changed here afterwards. */
  let upkeep = $state.raw<Upkeep>()
  let choosing = $state(false)
  /** What else the program has, behind the line of its version. */
  let options = $state(false)
  /** The window of the program that is open. */
  let opened = $state<'updates' | 'changes'>()
  // Apart from the changes of the other cards, which are dropped while one of their asking is on its way.
  const looking = new Asking()
  onMount(() => {
    if (program) void looking.run(async () => (upkeep = await app.ask({ type: 'upkeep' })))
  })

  const updating = $derived(program?.busy === 'updating')
  const restarting = $derived(program?.busy === 'restarting')
  const wentBack = $derived(program?.wentBack)
  const news = $derived(program && newer(program))
  const detail = $derived.by(() => {
    if (!program) return { text: '', wrong: false }
    const said = (text: string, wrong = false) => ({ text, wrong })
    if (program.problem) return said(t.general.problems[program.problem], true)
    if (program.contained) return said(t.general.byAdmin)
    if (updating) return said(t.general.updating)
    if (news) return said(program.packaged ? t.general.readyPackaged(news) : t.general.current(program.version))
    if (wentBack) {
      const { version, apartSince } = wentBack
      const apart = apartSince === undefined ? undefined : t.general.keptApart(version, dayAndTime(apartSince, clock()))
      return said(apart ?? t.general.wentBack(version), true)
    }
    const when = program.lookedAt === undefined ? undefined : dayAndTime(program.lookedAt, clock())
    const upToDate = (rest: string) => said(when === undefined ? rest : `${t.general.upToDate}. ${rest}`)
    if (program.stopped) return upToDate(t.general.stopped(program.stopped, program.selfUpdate))
    return upToDate(when === undefined ? t.general.neverLooked : t.general.lookedAt(when))
  })

  function choose(now: Opening, changed: Partial<Opening>) {
    const { window, icon } = { ...now, ...changed }
    void looking.run(async () => (upkeep = await app.ask({ type: 'setOpening', window, icon })))
  }

  /** Whether the notice about the sleep was sent to who asks. */
  let told = $state(false)

  /** Whether the sleep was allowed from here: its row stays where it was touched. */
  let allowed = $state(false)
  /** A refused sleep is said at once, not behind the line of the version. */
  const sleepFirst = $derived(allowed || upkeep?.awake === 'refused')

  const allow = () =>
    void looking.run(async () => {
      upkeep = await app.ask({ type: 'setAwake', on: true, fix: true })
      allowed = true
    })
  const tell = () =>
    void looking.run(async () => {
      await app.ask({ type: 'askAtTheComputer', awake: true })
      told = true
    })

  /** What one button does about a computer that did not let itself be kept awake. */
  const way = $derived.by(() => {
    const fix = upkeep?.awakeFix
    if (fix === 'away') return told ? undefined : { label: t.connectors.tellComputer, act: tell }
    return fix && { label: fix === 'allow' ? words.allow : words.openSettings, act: allow }
  })

  function restart() {
    // With nobody at work there is nothing to wait for.
    if (general.now?.atWork?.length) asking = true
    else void general.change({ type: 'restart', atOnce: false })
  }
</script>

{#snippet small(label: string, act: () => void, busy = false, named?: string, look?: 'strong')}
  <Button {look} class="h-11 flex-none px-4" aria-label={named} aria-busy={busy} onclick={act}>{label}</Button>
{/snippet}

{#snippet sleepRow(known: Upkeep)}
  {const refused = $derived(known.awake === 'refused')}
  {const said = $derived(known.awake === 'refused' ? words.notTaken(capitalized(computer.this)) : words.awake[known.awake!])}
  <ItemRow title={words.awake.name} detail={told ? t.connectors.told : said} wrong={refused && !told} link={way} wrap wholeTitle>
    {#snippet end()}<ComputerSwitch of="awake" upkeep={known} label={words.awake.name} onchange={(kept) => (upkeep = kept)} />{/snippet}
  </ItemRow>
{/snippet}

<RowsCard name="programa" title={t.settingsPage.groups.programa}>
  {#if program}
    <!-- A package of the system is never changed without whoever installs it there. -->
    {#if !program.contained && !program.packaged}
      <SwitchRow
        title={t.general.selfUpdate}
        help={t.general.selfUpdateHelp}
        on={program.selfUpdate}
        set={(on) => void general.change({ type: 'setSelfUpdate', on })}
      />
    {/if}
    <!-- The line of the version opens what else the program has. -->
    <ItemRow
      title={news ? t.general.available(news) : t.general.version(program.version)}
      detail={detail.text}
      wrong={detail.wrong}
      wrap
      wholeTitle
      onopen={() => (options = true)}
    >
      {#snippet end()}
        {#if program.contained}
          <!-- Changed by who takes care of the server, with no button here. -->
        {:else if program.latest}
          {@render small(t.general.update, () => void general.change({ type: 'updateProgram' }), updating, undefined, 'strong')}
        {:else}
          {@render small(t.general.look, () => void general.change({ type: 'lookProgram' }), program.busy === 'looking')}
        {/if}
      {/snippet}
    </ItemRow>
    <ItemRow title={t.general.restart} detail={restarting ? t.general.restarting : t.general.restartHelp} wrap>
      {#snippet end()}
        {#if restarting}
          {@render small(t.general.now, () => void general.change({ type: 'restart', atOnce: true }))}
        {:else}
          {@render small(t.general.restart, restart)}
        {/if}
      {/snippet}
    </ItemRow>
    {#if upkeep && sleepFirst}{@render sleepRow(upkeep)}{/if}
  {:else if map}
    <UsageMapRows {general} {map} />
  {/if}
  {#snippet after()}
    {#if general.asking.failure ?? looking.failure}<div class="pb-3"><Alert>{general.asking.failure ?? looking.failure}</Alert></div>{/if}
  {/snippet}
</RowsCard>

{#if options && program}
  <TitledModal title={t.general.options} onclose={() => (options = false)}>
    <ul class="flex flex-col gap-3">
      {#if !program.contained && !program.packaged}
        <ItemRow title={t.general.updates.row} detail={t.general.updates.chosen(program.atNight, program.test)} wrap>
          {#snippet end()}{@render small(words.change, () => (opened = 'updates'), false, t.general.updates.change)}{/snippet}
        </ItemRow>
        <Rule />
      {/if}
      {#if upkeep}
        {const known = $derived(upkeep)}
        {#if known.opening}
          {const opening = $derived(known.opening!)}
          {const chosen = $derived(opening.unopened ? t.general.openNoWindow : opening.window ? t.general.openInWindow : t.general.openInBrowser)}
          <ItemRow title={t.general.openIn} detail={chosen} wrap wholeTitle>
            {#snippet end()}
              <Segmented
                label={t.general.openIn}
                options={[
                  { value: 'window', label: t.general.openWindow },
                  { value: 'browser', label: t.general.openBrowser },
                ]}
                bind:value={() => (opening.window ? 'window' : 'browser'), (value) => choose(opening, { window: value === 'window' })}
              />
            {/snippet}
          </ItemRow>
          <SwitchRow
            title={t.general.iconRow}
            help={opening.unshown ? t.general.iconUnshown : t.general.iconHelp}
            on={opening.icon}
            set={(icon) => choose(opening, { icon })}
          />
        {/if}
        {#if known.autostart !== undefined}
          <ItemRow title={words.start.name} detail={words.start.help} wrap>
            {#snippet end()}<ComputerSwitch of="computer" upkeep={known} label={words.start.name} onchange={(kept) => (upkeep = kept)} />{/snippet}
          </ItemRow>
        {/if}
        {#if known.awake && !sleepFirst}{@render sleepRow(known)}{/if}
        <ItemRow title={words.folder} detail={upkeep.folder} wrap>
          {#snippet end()}{@render small(words.change, () => (choosing = true), false, words.changeFolder)}{/snippet}
        </ItemRow>
        <Rule />
      {/if}
      {#if !program.contained && program.changes}
        <ItemRow title={t.general.version(program.version)} detail="" wholeTitle>
          {#snippet end()}{@render small(t.general.changed, () => (opened = 'changes'))}{/snippet}
        </ItemRow>
      {/if}
      {#if map}
        <UsageMapRows {general} {map} />
      {/if}
    </ul>
    {#if general.asking.failure ?? looking.failure}<Alert>{general.asking.failure ?? looking.failure}</Alert>{/if}
  </TitledModal>
{/if}

{#if choosing && upkeep}
  <BotsFolderDialog folder={upkeep.folder} onclose={() => (choosing = false)} onchange={(kept) => (upkeep = kept)} />
{/if}

{#if asking}
  <RestartDialog {general} onclose={() => (asking = false)} />
{/if}

{#if opened === 'updates' && program}
  <UpdatesDialog {general} {program} onclose={() => (opened = undefined)} />
{:else if opened === 'changes' && program?.changes}
  <ChangesDialog {general} {program} changes={program.changes} onclose={() => (opened = undefined)} />
{/if}
