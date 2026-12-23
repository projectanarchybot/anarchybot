<script lang="ts">
  import { now as clock } from '../../lib/clock.svelte'
  import { timeOfDay } from '../../lib/format'
  import { dayOf } from '../../lib/page-format'
  import { t } from '../../lib/page-texts'
  import type { ProgramState } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Tag from '../../ui/Tag.svelte'
  import ItemRow from '../ItemRow.svelte'
  import SettingsCard from '../SettingsCard.svelte'
  import type { GeneralSettings } from './general.svelte'
  import RestartDialog from './RestartDialog.svelte'
  import Rule from './Rule.svelte'
  import SwitchRow from './SwitchRow.svelte'

  type Props = { general: GeneralSettings; program: ProgramState }
  let { general, program }: Props = $props()

  let asking = $state(false)

  const updating = $derived(program.busy === 'updating')
  const restarting = $derived(program.busy === 'restarting')
  const when = $derived(program.lookedAt === undefined ? undefined : `${dayOf(program.lookedAt, clock()).toLowerCase()}, ${timeOfDay(program.lookedAt)}`)
  const detail = $derived.by(() => {
    if (program.problem) return t.general.problems[program.problem]
    if (program.contained) return t.general.contained
    if (program.latest) return t.general.ready(program.latest)
    return when ? t.general.lookedAt(when) : t.general.neverLooked
  })

  function restart() {
    // With nobody at work there is nothing to wait for.
    if (general.now?.atWork?.length) asking = true
    else void general.change({ type: 'restart', atOnce: false })
  }
</script>

{#snippet small(label: string, act: () => void, busy = false)}
  <Button class="h-11 px-4" aria-busy={busy} onclick={act}>{label}</Button>
{/snippet}

<SettingsCard group="programa">
  {#snippet action()}
    {#if updating}
      <Tag tone="blue">{t.general.updating}</Tag>
    {:else if program.latest}
      <Tag tone="orange">{t.general.newVersion}</Tag>
    {:else if program.lookedAt !== undefined && !program.problem}
      <Tag tone="green"><span class="size-2 flex-none rounded-full bg-green" aria-hidden="true"></span>{t.general.upToDate}</Tag>
    {/if}
  {/snippet}
  {#if general.asking.failure}<Alert>{general.asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-3">
    {#if !program.contained}
      <SwitchRow
        title={t.general.selfUpdate}
        help={t.general.selfUpdateHelp}
        on={program.selfUpdate}
        set={(on) => void general.change({ type: 'setSelfUpdate', on })}
      />
      <Rule />
    {/if}
    <ItemRow title={t.general.version(program.version)} {detail} wrong={program.problem !== undefined} wrap>
      {#snippet end()}
        {#if program.contained}
          <!-- The image of the container is changed where it is run. -->
        {:else if program.latest}
          {@render small(t.general.update, () => void general.change({ type: 'updateProgram' }), updating)}
        {:else}
          {@render small(t.general.look, () => void general.change({ type: 'lookProgram' }), program.busy === 'looking')}
        {/if}
      {/snippet}
    </ItemRow>
    <Rule />
    <ItemRow title={t.general.restart} detail={restarting ? t.general.restarting : t.general.restartHelp} wrap>
      {#snippet end()}
        {#if restarting}
          {@render small(t.general.now, () => void general.change({ type: 'restart', atOnce: true }))}
        {:else}
          {@render small(t.general.restart, restart)}
        {/if}
      {/snippet}
    </ItemRow>
  </ul>
</SettingsCard>

{#if asking}
  <RestartDialog {general} onclose={() => (asking = false)} />
{/if}
