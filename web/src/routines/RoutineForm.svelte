<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { Asking } from '../lib/asking.svelte'
  import type { CallAddress, Flow, Routine, RoutinePlan, Routines, Workspace } from '../lib/protocol'
  import { newId, routineHref, ROUTINES } from '../lib/route'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import Unsaved from '../ui/Unsaved.svelte'
  import CallSecret from './CallSecret.svelte'
  import { newPlan, planOf } from './plan'
  import RunList from './RunList.svelte'
  import WhenPicker from './WhenPicker.svelte'

  type Props = {
    workspace: Workspace
    /** Absent for a new one. */
    routine?: Routine
    public: boolean
    /** The address just made, which the page keeps while this routine is the one open. */
    address?: CallAddress
    onaddress: (id: string, address: CallAddress) => void
    onchange: (routines: Routines) => void
  }
  let { workspace, routine, public: reachable, address, onaddress, onchange }: Props = $props()

  const app = useApp()
  const saving = new Asking()

  /** As the server has it, or as a new one starts. The page makes another form for another routine. */
  // svelte-ignore state_referenced_locally
  let saved = $state.raw<RoutinePlan>(routine ? planOf(routine) : newPlan(workspace, newId()))
  // svelte-ignore state_referenced_locally
  let draft = $state<RoutinePlan>(structuredClone(saved))
  let removing = $state(false)
  let replacing = $state(false)
  let flows = $state.raw<Flow[]>([])

  const runsFlow = $derived(draft.flowId !== undefined)
  $effect(() => {
    void workspace.flowsRev
    app.ask({ type: 'flows' }).then(
      (latest) => (flows = latest),
      () => {},
    )
  })

  function choose(target: 'agent' | 'flow') {
    if (target === 'flow') draft.flowId = flows[0]?.id ?? ''
    else delete draft.flowId
  }

  const agents = $derived(choosable(workspace.agents))
  const agent = $derived(app.agent(draft.agentId))
  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved))
  const callable = $derived(routine !== undefined && saved.when.kind === 'call')

  async function makeAddress() {
    replacing = false
    const id = draft.id
    await saving.run(async () => onaddress(id, await app.ask({ type: 'newCallAddress', id })))
  }

  async function save(): Promise<boolean> {
    const plan = $state.snapshot(draft)
    plan.name = plan.name.trim()
    // The switch of the list may have changed it meanwhile.
    plan.on = routine?.on ?? true
    const needsAddress = plan.when.kind === 'call' && (routine === undefined || saved.when.kind !== 'call')
    const done = await saving.run(async () => onchange(await app.ask({ type: 'putRoutine', routine: plan })))
    if (!done) return false
    saved = structuredClone(plan)
    draft = plan
    if (needsAddress) await makeAddress()
    if (routine === undefined) location.replace(routineHref(plan.id))
    return true
  }

  async function runNow() {
    if (dirty && !(await save())) return
    await saving.run(async () => onchange(await app.ask({ type: 'runRoutine', id: draft.id })))
  }

  async function remove() {
    removing = false
    const done = await saving.run(async () => onchange(await app.ask({ type: 'removeRoutine', id: draft.id })))
    if (!done) return
    // Nothing left to keep from being lost.
    saved = $state.snapshot(draft)
    location.replace(ROUTINES)
  }
</script>

<!-- Beside the list it completes it; on a phone it is the whole screen. -->
<svelte:element
  this={narrow.current ? 'main' : 'aside'}
  aria-label={saved.name || t.routinesPage.add}
  class="flex h-full min-w-0 flex-col max-mid:w-full mid:w-88 mid:flex-none mid:overflow-hidden mid:rounded-[24px] mid:surface wide:w-105">
  <form
    class="flex min-h-0 flex-1 flex-col"
    onsubmit={(event) => {
      event.preventDefault()
      void save()
    }}
  >
    <header class="flex flex-none items-center gap-2 px-5 pt-5 pb-3 max-mid:px-3 max-mid:pt-2">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={ROUTINES} />{/if}
      <input
        class="min-w-0 flex-1 rounded-xl bg-transparent px-1 text-18 font-semibold placeholder:text-muted"
        aria-label={t.routinesPage.name}
        placeholder={t.routinesPage.name}
        autocomplete="off"
        required
        bind:value={draft.name}
      />
      {#if !narrow.current}<IconButton icon="x" label={t.close} href={ROUTINES} />{/if}
    </header>

    <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 pt-1 pb-4 max-mid:px-4">
      {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
      <fieldset class="contents" disabled={!app.participates}>
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{t.routinesPage.target}</span>
        <Segmented
          label={t.routinesPage.target}
          options={[
            { value: 'agent', label: t.routinesPage.targets.agent },
            { value: 'flow', label: t.routinesPage.targets.flow },
          ]}
          fill
          bind:value={() => (runsFlow ? 'flow' : 'agent'), choose}
        />
      </div>
      {#if runsFlow}
        <label class="flex flex-col gap-2 font-medium">
          {t.routinesPage.flow}
          <Select class="font-normal" value={draft.flowId ?? ''} onchoose={(id) => (draft.flowId = id)}>
            {#each flows as one (one.id)}
              <option value={one.id}>{one.name}</option>
            {:else}
              <option value="">{t.routinesPage.noFlows}</option>
            {/each}
          </Select>
        </label>
      {:else}
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{t.routinesPage.who}</span>
        <span class="relative">
          <span class="pointer-events-none absolute top-2.5 left-3 z-10"><AgentBadge {agent} size={28} /></span>
          <Select class="w-full [&_select]:pl-13!" aria-label={t.routinesPage.who} value={draft.agentId} onchoose={(id) => (draft.agentId = id)}>
            {#each agents as one (one.id)}
              <option value={one.id}>{one.name}</option>
            {/each}
            {#if agent.removed}<option value={draft.agentId}>{agent.name}</option>{/if}
          </Select>
        </span>
      </div>
      {/if}
      <label class="flex flex-col gap-2 font-medium">
        {runsFlow ? t.routinesPage.request : t.routinesPage.task}
        <textarea
          class="control min-h-24 resize-none py-3 font-normal max-mid:text-16"
          placeholder={t.routinesPage.taskPlaceholder}
          required
          bind:value={draft.task}
        ></textarea>
      </label>
      <section class="flex flex-col gap-3">
        <h2 class="font-medium">{t.routinesPage.when}</h2>
        <WhenPicker bind:when={draft.when} />
        {#if draft.when.kind === 'call'}
          {#if address}
            <CallSecret {address} />
          {:else if callable}
            <Button class="h-10 self-start px-4.5" onclick={() => (replacing = true)}>{t.routinesPage.newAddress}</Button>
          {:else}
            <p class="text-13 text-muted">{t.routinesPage.saveFirst}</p>
          {/if}
          {#if !reachable}<p class="text-13 text-orange-ink">{t.routinesPage.onlyHere}</p>{/if}
        {/if}
      </section>
      <label class="flex flex-col gap-2 font-medium">
        {t.routinesPage.where}
        <Select class="font-normal" value={draft.where} onchoose={(where) => (draft.where = where as RoutinePlan['where'])}>
          {#each ['same', 'new'] as const as place (place)}
            <option value={place}>{t.routinesPage.places[place]}</option>
          {/each}
        </Select>
      </label>
      </fieldset>
      {#if routine && routine.runs.length > 0}
        <section class="flex flex-col gap-1">
          <h2 class="font-medium">{t.routinesPage.latest}</h2>
          <RunList runs={routine.runs} />
        </section>
      {/if}
    </div>

    {#if app.participates}
      <footer class="flex flex-none items-center gap-2 px-5 pt-2 pb-5 max-mid:px-4 max-mid:pb-3">
        {#if routine}
          <Button onclick={() => void runNow()}>{t.routinesPage.runNow}</Button>
          <Button look="quiet" onclick={() => (removing = true)}>{t.remove}</Button>
        {/if}
        <span class="flex-1"></span>
        <Button look="strong" class="h-10 px-4.5 max-mid:h-11" type="submit" aria-busy={saving.busy}>{t.form.save}</Button>
      </footer>
    {/if}
  </form>
</svelte:element>

<Unsaved {dirty} />
{#if removing}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(saved.name)}
    text={t.routinesPage.removeText}
    confirmLabel={t.form.removeConfirm(saved.name)}
    onconfirm={() => void remove()}
    oncancel={() => (removing = false)}
  />
{/if}
{#if replacing}
  <Confirm
    icon="retry"
    title={t.routinesPage.newAddressTitle}
    text={t.routinesPage.newAddressText}
    confirmLabel={t.routinesPage.newAddress}
    onconfirm={() => void makeAddress()}
    oncancel={() => (replacing = false)}
  />
{/if}
