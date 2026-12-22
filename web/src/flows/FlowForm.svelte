<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Flow, Workspace } from '../lib/protocol'
  import { flowHref, FLOWS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import SideForm from '../ui/SideForm.svelte'
  import { MOST_STEPS, newStep } from './flow'
  import RunDialog from './RunDialog.svelte'
  import StepCard from './StepCard.svelte'

  type Props = {
    workspace: Workspace
    /** Absent for a new one. */
    flow?: Flow
    /** As the form starts. */
    initial: Flow
    onchange: (flows: Flow[]) => void
  }
  let { workspace, flow, initial, onchange }: Props = $props()

  const app = useApp()
  const saving = new Asking()

  // The page makes another form for another flow.
  let saved = $state.raw<Flow>(untrack(() => initial))
  let draft = $state<Flow>(untrack(() => structuredClone(initial)))
  let running = $state(false)

  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved))

  function swap(from: number, to: number) {
    const moved = draft.steps[from]
    draft.steps[from] = draft.steps[to]
    draft.steps[to] = moved
  }

  async function save(): Promise<boolean> {
    const { id, projectId, name, steps } = $state.snapshot(draft)
    const plan = { id, projectId, name: name.trim(), steps }
    const done = await saving.run(async () => onchange(await app.ask({ type: 'putFlow', id, name: plan.name, steps })))
    if (!done) return false
    saved = structuredClone(plan)
    draft = plan
    if (flow === undefined) location.replace(flowHref(id))
    return true
  }

  async function runNow() {
    if (dirty && !(await save())) return
    running = true
  }

  async function remove() {
    const done = await saving.run(async () => onchange(await app.ask({ type: 'removeFlow', id: draft.id })))
    if (!done) return
    // Nothing left to keep from being lost.
    saved = $state.snapshot(draft)
    location.replace(FLOWS)
  }
</script>

<SideForm
  label={saved.name || t.flows.add}
  nameLabel={t.flows.name}
  bind:name={draft.name}
  maxlength={40}
  list={FLOWS}
  failure={saving.failure}
  busy={saving.busy}
  {dirty}
  onsave={() => void save()}
  run={{ label: t.flows.runNow, chosen: () => void runNow() }}
  removal={flow && { name: saved.name, text: t.flows.removeText, confirmed: () => void remove() }}
>
  <ol class="flex flex-col gap-2.5">
    {#each draft.steps as _, index (index)}
      <StepCard
        {workspace}
        bind:step={draft.steps[index]}
        number={index + 1}
        onup={index > 0 ? () => swap(index, index - 1) : undefined}
        ondown={index < draft.steps.length - 1 ? () => swap(index, index + 1) : undefined}
        onremove={draft.steps.length > 1 ? () => draft.steps.splice(index, 1) : undefined}
      />
    {/each}
  </ol>
  {#if draft.steps.length < MOST_STEPS}
    <Button class="flex h-11 items-center justify-center gap-2 border border-dashed border-outline" onclick={() => draft.steps.push(newStep(workspace))}>
      <Icon name="plus" size={16} />{t.flows.more}
    </Button>
  {/if}
  {#snippet after()}
    <p class="text-13 text-muted">{t.flows.explain}</p>
  {/snippet}
</SideForm>

{#if running}
  <RunDialog flowId={draft.id} onclose={() => (running = false)} />
{/if}
