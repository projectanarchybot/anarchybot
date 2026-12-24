<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import BotOptions from '../ui/BotOptions.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import You from '../ui/You.svelte'
  import BotsToPut from './BotsToPut.svelte'
  import type { FlowDraft } from './draft.svelte'
  import { MOST_STEPS, newStep, stepName } from './flow'
  import { addWay, MOST_WAYS, removeStep, removeWay, swapSteps } from './path'

  type Props = {
    workspace: Workspace
    draft: FlowDraft
    index: number
    onput: (agentId: string | undefined) => void
    onsave: () => void
    /** Beside the path there is a title and a way to close; under a step of a list neither is needed. */
    onclose?: () => void
  }
  let { workspace, draft, index, onput, onsave, onclose }: Props = $props()

  const app = useApp()
  const step = $derived(draft.steps[index]!)
  const number = $derived(index + 1)
  const person = $derived(step.agentId === undefined)
  /** Absent for a step of the person, and while no bot was chosen. */
  const agent = $derived(step.agentId ? app.agent(step.agentId) : undefined)
  const YOU = 'you'
  /** Nothing changes what a bot proposed before it is accepted, nor what a viewer reads. */
  const fixed = $derived(draft.proposed || !app.participates)
  const later = $derived(draft.steps.map((one, position) => ({ position, name: stepName(one, t.flows.unnamed(position + 1)) })).slice(index + 1))
  const moves = $derived([
    ...(index > 0 ? [{ name: t.flows.up, chosen: () => draft.change(swapSteps(draft.steps, index, index - 1), index - 1) }] : []),
    ...(index < draft.steps.length - 1 ? [{ name: t.flows.down, chosen: () => draft.change(swapSteps(draft.steps, index, index + 1), index + 1) }] : []),
  ])

  function who(id: string) {
    if (id !== YOU) step.agentId = id
    else {
      delete step.agentId
      step.wait = false
    }
  }

  function leadTo(at: number, to: string) {
    if (to === '') step.ways = []
    else if (step.ways[at]) step.ways[at].to = Number(to)
    else step.ways = [{ to: Number(to) }]
  }
</script>

<div class={['flex flex-col gap-4', onclose ? 'min-h-0 flex-1' : 'rounded-3xl surface p-4']}>
  {#if onclose}
    <header class="flex items-center gap-2">
      <h2 class="min-w-0 flex-1 truncate text-18 font-semibold">{stepName(step, t.flows.unnamed(number))}</h2>
      {#if !fixed && moves.length > 0}<RowMenu label={t.flows.move(number)} items={moves} />{/if}
      <IconButton icon="x" label={t.close} onclick={onclose} />
    </header>
  {/if}
  <div class={['flex flex-col gap-4', onclose && 'min-h-0 flex-1 overflow-y-auto p-0.5 -m-0.5']}>
    <fieldset class="contents" disabled={fixed}>
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{t.flows.who}</span>
        <span class="relative">
          <span class="pointer-events-none absolute top-2.5 left-2.5 z-10">
            {#if agent}<Bot {agent} size={40} state="listening" still />{:else if person}<You size={40} />{/if}
          </span>
          <Select class={['w-full [&_select]:h-15! [&_select]:font-semibold', (agent || person) && '[&_select]:pl-16!'].filter(Boolean).join(' ')} aria-label={t.flows.agent(number)} value={step.agentId ?? YOU} onchoose={who}>
            <BotOptions agents={workspace.agents} chosen={step.agentId} />
            <!-- A flow begins with a bot. -->
            {#if index > 0}<option value={YOU}>{t.you}</option>{/if}
          </Select>
        </span>
      </div>
      <label class="flex flex-col gap-2 font-medium">
        {t.flows.what}
        <textarea
          class="control min-h-27.5 resize-none py-3 font-normal max-mid:text-16"
          aria-label={t.flows.task(number)}
          placeholder={person ? t.flows.yourPlaceholder : t.flows.taskPlaceholder}
          required
          bind:value={step.task}
        ></textarea>
      </label>
      {#if !person}
        <div class="flex flex-col gap-2">
          <span class="font-medium" aria-hidden="true">{t.flows.beforeDoing}</span>
          <Segmented
            label={t.flows.beforeStep(number)}
            options={[
              { value: 'ask', label: t.flows.askFirst },
              { value: 'straight', label: t.flows.straight },
            ]}
            fill
            bind:value={() => (step.wait ? 'ask' : 'straight'), (value) => (step.wait = value === 'ask')}
          />
        </div>
      {/if}
      {#if agent || person}<p class="text-13 text-muted">{agent ? t.flows.receives(agent.name) : t.flows.yoursReceives}</p>{/if}
      {#if later.length > 0}
        <div class="flex flex-col gap-2" role="group" aria-label={t.flows.after}>
          <span class="font-medium" aria-hidden="true">{t.flows.after}</span>
          {#each step.ways.length > 0 ? step.ways : [undefined] as way, at (at)}
            <div class="flex flex-col gap-2">
              <div class="flex items-center gap-1">
                <Select class="min-w-0 flex-1" aria-label={t.flows.leadsTo(at + 1)} value={String(way?.to ?? '')} onchoose={(to) => leadTo(at, to)}>
                  {#each later as one (one.position)}
                    <option value={String(one.position)}>{one.name}</option>
                  {/each}
                  {#if step.ways.length < 2}<option value="">{t.flows.end}</option>{/if}
                </Select>
                {#if step.ways.length > 1 && !fixed}
                  <IconButton icon="trash" label={t.flows.takeWay(at + 1)} size={44} onclick={() => draft.change(removeWay(draft.steps, index, at), index)} />
                {/if}
              </div>
              {#if way && step.ways.length > 1}
                <input
                  class="control h-11 max-mid:text-16"
                  aria-label={t.flows.when(at + 1)}
                  placeholder={t.flows.whenPlaceholder}
                  maxlength="120"
                  required
                  bind:value={() => way.if ?? '', (value) => (way.if = value)}
                />
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </fieldset>
    {#if !fixed && step.ways.length < MOST_WAYS && draft.steps.length < MOST_STEPS && later.length > 0}
      <Button class="h-11 flex-none border border-dashed border-outline" onclick={() => draft.change(addWay(draft.steps, index, newStep(workspace)), index)}>
        {t.flows.addWay}
      </Button>
    {/if}
    {#if !fixed && onclose}<div class="mt-auto"><BotsToPut {workspace} full={draft.steps.length >= MOST_STEPS} {onput} /></div>{/if}
  </div>
  {#if !fixed}
    <footer class="flex flex-none gap-2">
      <Button class="h-11 flex-1" inert={draft.steps.length < 2} onclick={() => draft.change(removeStep(draft.steps, index))}>{t.flows.takeStep}</Button>
      {#if onclose}<Button look="strong" class="h-11 flex-1" aria-busy={draft.saving.busy} disabled={draft.unchosen} onclick={onsave}>{t.form.save}</Button>{/if}
    </footer>
  {/if}
</div>
