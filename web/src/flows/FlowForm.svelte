<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Flow, Workspace } from '../lib/protocol'
  import { flowHref, FLOWS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Unsaved from '../ui/Unsaved.svelte'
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
  let removing = $state(false)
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
    removing = false
    const done = await saving.run(async () => onchange(await app.ask({ type: 'removeFlow', id: draft.id })))
    if (!done) return
    // Nothing left to keep from being lost.
    saved = $state.snapshot(draft)
    location.replace(FLOWS)
  }
</script>

<!-- Beside the list it completes it; on a phone it is the whole screen. -->
<svelte:element
  this={narrow.current ? 'main' : 'aside'}
  aria-label={saved.name || t.flows.add}
  class="flex h-full min-w-0 flex-col max-mid:w-full mid:w-88 mid:flex-none mid:overflow-hidden mid:rounded-[24px] mid:surface wide:w-105"
>
  <form
    class="flex min-h-0 flex-1 flex-col"
    onsubmit={(event) => {
      event.preventDefault()
      void save()
    }}
  >
    <header class="flex flex-none items-center gap-2 px-5 pt-5 pb-3 max-mid:px-3 max-mid:pt-2">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={FLOWS} />{/if}
      <input
        class="min-w-0 flex-1 rounded-xl bg-transparent px-1 text-18 font-semibold placeholder:text-muted"
        aria-label={t.flows.name}
        placeholder={t.flows.name}
        autocomplete="off"
        maxlength={40}
        required
        bind:value={draft.name}
      />
      {#if !narrow.current}<IconButton icon="x" label={t.close} href={FLOWS} />{/if}
    </header>

    <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-5 pt-1 pb-4 max-mid:px-4">
      {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
      <fieldset class="contents" disabled={!app.participates}>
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
      </fieldset>
      <p class="text-13 text-muted">{t.flows.explain}</p>
    </div>

    {#if app.participates}
      <footer class="flex flex-none items-center gap-2 px-5 pt-2 pb-5 max-mid:px-4 max-mid:pb-3">
        <Button onclick={() => void runNow()}>{t.flows.runNow}</Button>
        {#if flow}<Button look="quiet" onclick={() => (removing = true)}>{t.remove}</Button>{/if}
        <span class="flex-1"></span>
        <Button look="strong" class="h-10 px-4.5 max-mid:h-11" type="submit" aria-busy={saving.busy}>{t.form.save}</Button>
      </footer>
    {/if}
  </form>
</svelte:element>

<Unsaved {dirty} />
{#if running}
  <RunDialog flowId={draft.id} onclose={() => (running = false)} />
{/if}
{#if removing}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(saved.name)}
    text={t.flows.removeText}
    confirmLabel={t.form.removeConfirm(saved.name)}
    onconfirm={() => void remove()}
    oncancel={() => (removing = false)}
  />
{/if}
