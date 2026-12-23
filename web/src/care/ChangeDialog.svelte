<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { Autonomy, BotChange, Routine, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Modal from '../ui/Modal.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import BotRow from './BotRow.svelte'
  import { untilAt } from './hours'
  import Tick from './Tick.svelte'

  type Props = { workspace: Workspace; onclose: () => void }
  let { workspace, onclose }: Props = $props()

  const LEVELS: readonly Autonomy[] = ['read', 'ask', 'act']

  const app = useApp()
  const titleId = $props.id()
  const bots = $derived(choosable(workspace.agents))
  let chosen = $state<Record<string, boolean>>({})
  const picked = $derived(bots.filter((one) => chosen[one.id]))
  let time = $state<string>()
  /** Bots still to be asked about, one by one, before they get more. */
  let loosening = $state.raw<BotChange[]>([])
  /** What the last change did, to take back. */
  let done = $state.raw<BotChange[]>([])
  let said = $state<string>()
  let failure = $state<string>()

  const named = (ids: string[]) => ids.map((id) => app.agent(id).name).join(', ')
  const reversed = (change: BotChange): BotChange => ({ ...change, from: change.to, to: change.from }) as BotChange

  async function send(changes: BotChange[]): Promise<BotChange[]> {
    const project = workspace.project?.id
    if (!project || changes.length === 0) return []
    const left = await app.ask({ type: 'changeBots', projectId: project, changes })
    said = left.length > 0 ? t.care.leftAsItWas(named(left)) : undefined
    return changes.filter((one) => !left.includes(one.agentId))
  }

  async function change(changes: BotChange[], keeping: BotChange[] = []) {
    failure = undefined
    try {
      done = [...keeping, ...(await send(changes))]
      said ??= done.length > 0 ? t.care.changed : undefined
    } catch (error) {
      failure = why(error)
    }
  }

  async function setLevel(to: Autonomy) {
    failure = undefined
    try {
      const changes: BotChange[] = []
      for (const bot of picked) {
        const { autonomy: from } = await app.ask({ type: 'profile', agentId: bot.id })
        if (from !== to) changes.push({ what: 'autonomy', agentId: bot.id, from, to })
      }
      const gets = (one: BotChange) => one.what === 'autonomy' && LEVELS.indexOf(one.to) > LEVELS.indexOf(one.from)
      await change(changes.filter((one) => !gets(one)))
      loosening = changes.filter(gets)
    } catch (error) {
      failure = why(error)
    }
  }

  async function setTime() {
    const to = time
    if (!to) return
    try {
      const routines: Routine[] = await app.ask({ type: 'routines' })
      const changes: BotChange[] = routines.flatMap((routine) =>
        routine.when.kind === 'clock' && chosen[routine.agentId] && routine.when.at !== to
          ? [{ what: 'time', agentId: routine.agentId, routineId: routine.id, from: routine.when.at, to }]
          : [],
      )
      time = undefined
      if (changes.length === 0) said = t.care.noHours
      else await change(changes)
    } catch (error) {
      failure = why(error)
    }
  }

  const more = $derived([
    ...LEVELS.map((level) => ({ name: t.form.beforeNames[level], chosen: () => void setLevel(level) })),
    {
      name: t.care.pauseTomorrow,
      chosen: () => void app.ask({ type: 'pause', agentIds: picked.map((one) => one.id), until: untilAt('tomorrow', now()) }).then(onclose),
    },
    {
      name: t.care.hide,
      chosen: () => void app.ask({ type: 'hide', agentIds: picked.map((one) => one.id), hidden: true }).then(onclose),
    },
  ])
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto p-5">
    <h2 class="text-20 font-semibold" id={titleId}>{t.care.changeSeveral}</h2>
    {#each bots as bot (bot.id)}
      <BotRow as="label" title={bot.name} detail={bot.role}>
        {#snippet lead()}<Tick bind:checked={() => chosen[bot.id] ?? false, (value) => (chosen[bot.id] = value)} label={bot.name} />{/snippet}
        {#snippet end()}<Bot agent={bot} size={32} state="resting" still />{/snippet}
      </BotRow>
    {/each}
    {#if time !== undefined}
      <div class="flex items-center gap-2">
        <input type="time" class="control h-11 flex-1" aria-label={t.care.hour} bind:value={time} />
        <Button look="strong" class="h-11 px-4" onclick={() => void setTime()}>{t.care.apply}</Button>
      </div>
    {/if}
    <div class="flex items-center gap-1.5">
      <span class="flex-1 font-medium" role="status">{t.care.chosen(picked.length)}</span>
      <Button class="h-11 px-4" inert={picked.length === 0} onclick={() => (time = '07:00')}>{t.care.hour}</Button>
      {#snippet trigger(id: string)}
        <Button class="h-11 px-4" popovertarget={id} inert={picked.length === 0} onclick={() => {}}>{t.care.more}</Button>
      {/snippet}
      <RowMenu label={t.care.more} items={more} {trigger} />
    </div>
    {#if said}
      <div class="flex items-center gap-3">
        <p class="flex-1 text-13 text-muted" role="status">{said}</p>
        {#if done.length > 0}
          <Button class="h-11 px-4" onclick={() => void change(done.map(reversed)).then(() => (done = []))}>{t.care.undo}</Button>
        {/if}
      </div>
    {/if}
    {#if failure}<Alert>{failure}</Alert>{/if}
  </div>
</Modal>

{#if loosening[0]}
  {const next = $derived(loosening[0]!)}
  <Confirm
    icon="shield"
    title={t.care.loosenTitle(app.agent(next.agentId).name)}
    text={next.what === 'autonomy' ? t.form.beforeHelp[next.to] : ''}
    confirmLabel={next.what === 'autonomy' ? t.form.beforeNames[next.to] : t.care.apply}
    onconfirm={() => {
      loosening = loosening.slice(1)
      void change([next], done)
    }}
    oncancel={() => (loosening = loosening.slice(1))}
  />
{/if}
