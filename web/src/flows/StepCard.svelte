<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { PathStep, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import BotOptions from '../ui/BotOptions.svelte'
  import Select from '../ui/Select.svelte'
  import Switch from '../ui/Switch.svelte'

  type Props = {
    workspace: Workspace
    step: PathStep
    number: number
    /** Absent where there is nowhere to go, or nothing may be taken. */
    onup?: () => void
    ondown?: () => void
    onremove?: () => void
  }
  let { workspace, step = $bindable(), number, onup, ondown, onremove }: Props = $props()

  const app = useApp()
  const agent = $derived(app.agent(step.agentId ?? ''))
  const items = $derived([
    ...(onup ? [{ name: t.flows.up, chosen: onup }] : []),
    ...(ondown ? [{ name: t.flows.down, chosen: ondown }] : []),
    ...(onremove ? [{ name: t.flows.takeOut, danger: true, chosen: onremove }] : []),
  ])
</script>

<li class="flex flex-col gap-2.5 rounded-[20px] bg-field p-3.5">
  <div class="flex items-center gap-2.5">
    <span class="flex size-6 flex-none items-center justify-center rounded-full bg-card text-12 font-semibold tabular-nums" aria-hidden="true">{number}</span>
    <Bot {agent} size={28} />
    <Select look="bare" class="min-w-0 flex-1" aria-label={t.flows.agent(number)} value={step.agentId ?? ''} onchoose={(id) => (step.agentId = id)}>
      <BotOptions agents={workspace.agents} chosen={step.agentId ?? ''} />
    </Select>
    {#if items.length > 0}<RowMenu label={t.flows.moveOrRemove(number)} size={44} {items} />{/if}
  </div>
  <textarea
    class="control min-h-16 resize-none bg-card py-2.5 max-mid:text-16"
    aria-label={t.flows.task(number)}
    placeholder={t.flows.taskPlaceholder}
    required
    bind:value={step.task}
  ></textarea>
  <label class="flex min-h-9 items-center gap-2.5">
    <span class={['flex flex-1 items-center gap-2 text-13', step.wait ? 'text-orange-ink' : 'text-muted']}>
      <Icon name="hand" size={16} class="max-mid:hidden" />{t.flows.wait}
    </span>
    <Switch aria-label={t.flows.waitFor(number)} checked={step.wait} onchange={(event) => (step.wait = event.currentTarget.checked)} />
  </label>
</li>
