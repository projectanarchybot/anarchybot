<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { capitalized, fileSize, seenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import ItemRow from '../settings/ItemRow.svelte'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import { newer, type GeneralSettings } from '../settings/general/general.svelte'
  import Rule from '../settings/general/Rule.svelte'
  import SwitchRow from '../settings/general/SwitchRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Tag from '../ui/Tag.svelte'
  import CopyWindow from './CopyWindow.svelte'
  import HappenedWindow from './HappenedWindow.svelte'
  import { useLooked } from './looked.svelte'
  import RemoveWindow from './RemoveWindow.svelte'
  import RepairWindow from './RepairWindow.svelte'

  /** Everything of the server in one place, each thing with the button that solves it. */
  let { general }: { general: GeneralSettings } = $props()

  const app = useApp()
  const looked = useLooked()
  // Apart, so that a button does not wait for the disk to be measured.
  const loading = new Asking()
  const doing = new Asking()
  onMount(() => void loading.run(() => Promise.all([looked.check(), looked.measure()])))

  let opened = $state<'repair' | 'happened' | 'copies' | 'remove'>()
  /** The row whose button was pressed last, which shows that it is on its way. */
  let pressed = $state<'program' | 'copy' | 'space'>()
  const busy = (row: typeof pressed) => doing.busy && pressed === row

  function press(row: typeof pressed, what: unknown, work: () => Promise<unknown>) {
    pressed = row
    void doing.inTurn(what, work)
  }

  const found = $derived(looked.checkup)
  const space = $derived(looked.space)
  const backup = $derived(app.settings?.backup)
  const program = $derived(general.now?.program)
  const paused = $derived(app.workspace?.botsPaused === true)

  const programSaid = $derived.by(() => {
    if (!program) return { text: t.settingsPage.loading, wrong: false }
    const said = (text: string, wrong = false) => ({ text, wrong })
    if (program.problem) return said(t.general.problems[program.problem], true)
    if (program.busy === 'updating') return said(t.general.updating)
    const latest = newer(program)
    if (latest) return said(t.general.ready(latest))
    const settled = program.lookedAt !== undefined && !program.wentBack
    return said(settled ? t.care.server.upToDate(program.version) : t.general.version(program.version))
  })
  const copySaid = $derived.by(() => {
    if (!backup) return t.settingsPage.loading
    if (backup.failed) return t.backup.failed
    return backup.at === undefined ? t.backup.none : capitalized(seenAt(backup.at, now()))
  })
  const spaceSaid = $derived.by(() => {
    if (!space) return t.settingsPage.loading
    const free = fileSize(Math.max(0, space.total - space.used))
    return space.cleanable > 0 ? t.care.server.freeAndCleanable(free, fileSize(space.cleanable)) : t.care.server.free(free)
  })
  const failure = $derived(doing.failure ?? loading.failure)
</script>

<SettingsCard group="tudo" title={app.workspace?.serverName}>
  {#snippet action()}
    {#if found}
      {#if found.problems.length === 0}
        <Tag tone="green"><span class="size-2 flex-none rounded-full bg-green" aria-hidden="true"></span>{t.care.server.fine}</Tag>
      {:else}
        <Tag tone="orange">{t.care.server.attention}</Tag>
      {/if}
    {/if}
  {/snippet}
  {#if failure}<Alert>{failure}</Alert>{/if}
  <ul class="flex flex-col gap-4">
    <ItemRow strong wholeTitle wrap title={t.care.server.program} detail={programSaid.text} wrong={programSaid.wrong}>
      {#snippet end()}
        <!-- The image of a container is changed where it is run. -->
        {#if program && !program.contained}
          <Button
            class="h-11 px-4"
            aria-busy={busy('program') || program.busy !== undefined}
            onclick={() => {
              const type = program.latest ? 'updateProgram' : 'lookProgram'
              press('program', type, async () => (general.now = await app.ask({ type })))
            }}
          >
            {program.latest ? t.general.update : t.general.look}
          </Button>
        {/if}
      {/snippet}
    </ItemRow>
    <ItemRow strong wholeTitle wrap title={t.care.server.copy} detail={copySaid} wrong={backup?.failed} onopen={backup ? () => (opened = 'copies') : undefined}>
      {#snippet end()}
        <Button class="h-11 px-4" aria-busy={busy('copy')} onclick={() => press('copy', 'backUp', () => app.change({ type: 'backUp' }))}>
          {t.care.server.copyNow}
        </Button>
      {/snippet}
    </ItemRow>
    <ItemRow strong wholeTitle wrap title={t.care.server.space} detail={spaceSaid}>
      {#snippet end()}
        {#if space && space.cleanable > 0}
          <Button class="h-11 px-4" aria-busy={busy('space')} onclick={() => press('space', 'cleanSpace', () => looked.free({ type: 'cleanSpace' }))}>
            {t.care.server.clean}
          </Button>
        {/if}
      {/snippet}
    </ItemRow>
    <SwitchRow
      strong
      title={t.care.server.bots}
      help={paused ? t.care.server.pausedHelp : t.care.server.pauseHelp}
      on={!paused}
      set={(on) => press(undefined, { paused: !on }, async () => (general.now = await app.ask({ type: 'setBotsPaused', paused: !on })))}
    />
    <Rule />
  </ul>
  <div class="flex flex-wrap gap-2">
    <Button class="h-11 flex-1 px-4" onclick={() => (opened = 'repair')}>{t.care.fixing.title}</Button>
    <Button look="quiet" class="h-11 flex-1 px-4" onclick={() => (opened = 'happened')}>{t.care.happened.title}</Button>
  </div>
  <Button look="quiet" class="h-11 self-center px-4" onclick={() => (opened = 'remove')}>{t.care.removing.open}</Button>
</SettingsCard>

{#if opened === 'repair'}
  <RepairWindow onclose={() => (opened = undefined)} onrestore={() => (opened = 'copies')} />
{:else if opened === 'happened'}
  <HappenedWindow onclose={() => (opened = undefined)} />
{:else if opened === 'copies'}
  <CopyWindow copies={backup?.copies ?? []} onclose={() => (opened = undefined)} />
{:else if opened === 'remove'}
  <RemoveWindow onclose={() => (opened = undefined)} />
{/if}
