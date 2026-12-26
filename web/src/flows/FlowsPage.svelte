<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Seldom opened.
  const forEachDialog = lazy(() => import('./ForEachDialog.svelte'))
  const versionsDialog = lazy(() => import('./VersionsDialog.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import type { Flow, FlowRun, Routine, Workspace } from '../lib/protocol'
  import { APPS, FLOWS, flowHref, NEW_FLOW_ID, newConversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import AddLink from '../ui/AddLink.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Examples from '../ui/Examples.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import NoBot from '../ui/NoBot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Unsaved from '../ui/Unsaved.svelte'
  import { FlowDraft } from './draft.svelte'
  import { faceOf } from '../routines/examples'
  import { FLOW_EXAMPLES, fromSample, SHAPES, type FlowExample } from './examples'
  import { MOST_STEPS, newFlow, newStep } from './flow'
  import FlowActions from './FlowActions.svelte'
  import FlowCanvas from './FlowCanvas.svelte'
  import FlowList from './FlowList.svelte'
  import FlowName from './FlowName.svelte'
  import FlowPills from './FlowPills.svelte'
  import FlowStart from './FlowStart.svelte'
  import { addBeside, addStep, canBeside, groupsOf } from './path'
  import PathList from './PathList.svelte'
  import BatchCard from './BatchCard.svelte'
  import RunDialog from './RunDialog.svelte'
  import RunTrouble from './RunTrouble.svelte'
  import StepPanel from './StepPanel.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  let flows = $state.raw<Flow[]>()
  let routines = $state.raw<Routine[]>([])
  /** The flow being asked what to run for. */
  let starting = $state<string>()
  /** The flow being asked which list to be done for. */
  let listing = $state<string>()
  let remembering = $state(false)
  /** Counted up when the flow on screen is to be read again. */
  let restored = $state(0)
  /** What the next new one begins with. */
  let sample = $state.raw<Flow>()
  let showing = $state(false)
  /** The one shown where the address names none. It stays while the person works on it. */
  let first = $state<string>()

  // Anything that happens may have changed them: another tab, another project, a routine.
  $effect(() => {
    void workspace
    app.ask({ type: 'flows' }).then(
      (latest) => (flows = latest),
      () => {},
    )
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest.list),
      () => {},
    )
  })

  // The runs of the items of a list are told by the card of the list.
  const ownRuns = (flow: { id: string }) => (workspace.runs ?? []).filter((one) => one.flowId === flow.id && !one.batch)
  const troubled = (run: FlowRun) => (run.state === 'running' || run.state === 'failed') && run.steps.some((step) => step.state === 'failed' || step.late)
  const runOf = (flow: { id: string }) => {
    const runs = ownRuns(flow)
    return runs.find((one) => one.state === 'running') ?? runs.find(troubled)
  }
  const routineOf = (flow: { id: string }) => routines.find((one) => one.flowId === flow.id && one.on)
  const urgency = (flow: Flow) => {
    const run = runOf(flow)
    return run?.state === 'running' ? (run.waiting ? 1 : 0) : 2
  }
  // What is going on comes first, then what waits for the person.
  const ordered = $derived((flows ?? []).toSorted((a, b) => urgency(a) - urgency(b)))

  $effect(() => {
    if (flows && !flows.some((one) => one.id === first)) first = untrack(() => ordered[0]?.id)
  })

  const id = $derived(app.route.page === 'flows' ? app.route.id : undefined)
  const asked = $derived(id ?? (narrow.current ? undefined : first))
  const shown = $derived(asked === NEW_FLOW_ID || flows?.some((one) => one.id === asked) ? asked : undefined)
  const draft = $derived.by(() => {
    void restored
    if (shown === undefined) return
    return untrack(() => {
      const known = flows?.find((one) => one.id === shown)
      return new FlowDraft(known ?? sample ?? newFlow(workspace, newId()), known === undefined)
    })
  })
  $effect(() => {
    if (id !== NEW_FLOW_ID) sample = undefined
    else showing = false
  })

  const run = $derived.by(() => {
    const going = draft && runOf(draft)
    // What was changed here is not what is running.
    return going && !draft.dirty && going.steps.length === draft.steps.length ? going : undefined
  })
  const changes = $derived(draft !== undefined && !draft.proposed && app.participates)
  // Only a saved flow of one who may change it says how it begins.
  const begins = $derived(changes && !draft!.fresh)
  const trouble = $derived.by(() => {
    const one = draft && runOf(draft)
    return one && troubled(one) ? one : undefined
  })
  const batch = $derived(workspace.batches?.find((one) => one.flowId === draft?.id))
  const together = $derived(draft !== undefined && groupsOf(draft.steps).length > 0)
  const bots = $derived(choosable(workspace.agents))
  const main = $derived(bots.find((one) => one.id === app.assistantId) ?? bots[0])
  const examples = $derived(
    bots.length === 0
      ? []
      : FLOW_EXAMPLES.map((key) => {
          const { name, steps } = fromSample(workspace, key, key)
          // A flow begins with a bot.
          return { key, agent: faceOf(SHAPES[key].who[0]!), name, detail: t.flows.steps(steps.length) }
        }),
  )

  const latest = (list: Flow[]) => (flows = list)

  function use(key: string) {
    sample = fromSample(workspace, key as FlowExample, newId())
    showing = false
    location.hash = flowHref(NEW_FLOW_ID)
  }

  function put(agentId: string | undefined, after?: number) {
    if (!draft || !changes || draft.steps.length >= MOST_STEPS) return
    const position = after ?? draft.chosen ?? draft.steps.length - 1
    draft.change(addStep(draft.steps, position, { agentId, task: '', wait: false }), position + 1)
  }

  function putBeside(agentId: string, index: number) {
    if (!draft || draft.steps.length >= MOST_STEPS || !canBeside(draft.steps, index)) return
    draft.change(addBeside(draft.steps, index, { ...newStep(workspace), agentId }), index + 1)
  }

  async function save(): Promise<boolean> {
    if (!draft || !(await draft.save(app, latest))) return false
    if (id === NEW_FLOW_ID) location.replace(flowHref(draft.id))
    return true
  }

  async function runNow() {
    if (!draft || ((draft.dirty || draft.fresh) && !(await save()))) return
    starting = draft.id
  }

  async function remove() {
    if (draft && (await draft.remove(app, latest))) location.replace(FLOWS)
  }
</script>

{#snippet add()}
  <!-- Whoever only reads adds nothing. -->
  {#if app.participates && main}
    {#if !narrow.current && ordered.length > 0}
      <Button class="h-11 px-4.5" aria-pressed={showing} onclick={() => (showing = !showing)}>{t.flows.examples}</Button>
    {/if}
    <AddLink label={t.flows.add} href={flowHref(NEW_FLOW_ID)} tall />
  {/if}
{/snippet}

{#snippet ready()}
  {#if app.participates && examples.length > 0}
    <section class="flex flex-col gap-2" aria-labelledby="examples">
      <h2 class="text-16 font-semibold" id="examples">{t.flows.examplesTitle}</h2>
      <Examples label={t.flows.examplesTitle} {examples} onuse={use} />
    </section>
  {/if}
{/snippet}

{#snippet actions(of: FlowDraft, saves: boolean)}
  <FlowActions draft={of} {saves} onsave={() => void save()} onrun={() => void runNow()} onremove={() => void remove()} onaccept={() => void of.accept(app, latest)} onpause={(paused) => void of.pause(app, paused, latest)} />
{/snippet}

{#snippet start()}
  {#if draft}<FlowStart {workspace} flow={draft} routine={routineOf(draft)} />{/if}
{/snippet}

{#snippet cards()}
  {#if trouble}<RunTrouble run={trouble} />{/if}
  {#if batch}<BatchCard {batch} flow={flows?.find((one) => one.id === batch.flowId)} />{/if}
{/snippet}

{#snippet versions()}
  {#if draft && !draft.fresh && !draft.proposed}
    <IconButton icon={more.history} label={t.flows.versions} size={44} onclick={() => (remembering = true)} />
  {/if}
{/snippet}

{#snippet panel(index: number)}
  {#if draft}<StepPanel {workspace} {draft} {index} onput={(agentId) => put(agentId)} onsave={() => void save()} />{/if}
{/snippet}

{#if !narrow.current}
  <SectionPage app="fluxos" aside={add} close>
    <div class="flex h-full min-h-0 flex-col mid:-mx-7 mid:-mb-7 mid:h-[calc(100%+28px)]">
      {#if ordered.length > 0}
        <FlowPills flows={ordered} {runOf} {routineOf} selected={draft?.id}>
          {#if draft && !showing && !draft.fresh && !draft.proposed}
            <Button look="quiet" class="flex h-11 items-center gap-2 px-3" onclick={() => (remembering = true)}><Icon name={more.history} />{t.flows.versions}</Button>
          {/if}
        </FlowPills>
      {/if}
      <div class="flex min-h-0 flex-1 flex-col border-t border-line bg-window">
        {#if draft && !showing}
          <div class="flex flex-none flex-wrap items-center gap-2 px-6 pt-3">
            <FlowName {draft} onsave={() => void save()} />
            <span class="flex flex-1 flex-wrap items-center gap-2">{@render actions(draft, changes && draft.chosen === undefined && (draft.dirty || draft.fresh))}</span>
          </div>
          {#if draft.saving.failure}<div class="flex-none px-6 pt-2"><Alert>{draft.saving.failure}</Alert></div>{/if}
          <div class="relative min-h-0 flex-1">
            <FlowCanvas
              {workspace}
              steps={draft.steps}
              {run}
              chosen={draft.chosen}
              onchoose={(index) => (draft.chosen = index)}
              onput={changes ? put : undefined}
              onbeside={changes ? putBeside : undefined}
              start={begins ? start : undefined}
            />
          </div>
          <!-- Under the path, never over it: on a narrow screen it would hide a step. -->
          {#if changes && main}
            <div class="flex flex-none flex-wrap items-center gap-2 px-6 pt-2 pb-6">
              <a class="flex min-h-13 items-center gap-2.5 rounded-full surface py-2 pr-5 pl-3" href={newConversationHref(main.id)}>
                <Bot agent={main} size={32} state="listening" still />{together ? t.flows.helpTogether : t.flows.help}
              </a>
              {#if draft.steps.length < MOST_STEPS}
                <Button class="h-11 surface px-4.5" onclick={() => put(main.id)}>{t.flows.more}</Button>
              {/if}
            </div>
          {/if}
        {:else}
          <div class="min-h-0 flex-1 overflow-y-auto p-6">
            {#if flows && ordered.length === 0}
              {#if main}<p class="pb-4 text-muted">{t.flows.none}</p>{:else}<NoBot />{/if}
            {/if}
            {#if flows}{@render ready()}{/if}
          </div>
        {/if}
      </div>
    </div>
  </SectionPage>
  {#if draft && !showing && draft.chosen === undefined && (trouble || batch)}
    <aside class="flex min-h-0 w-75 flex-none flex-col gap-3 overflow-y-auto" aria-label={t.flows.title}>{@render cards()}</aside>
  {:else if draft && !showing && draft.chosen !== undefined && draft.steps[draft.chosen]}
    <aside class="flex min-h-0 w-75 flex-none flex-col rounded-3xl surface p-5" aria-label={t.flows.unnamed(draft.chosen + 1)}>
      {#key draft.chosen}
        <StepPanel {workspace} {draft} index={draft.chosen} onput={(agentId) => put(agentId)} onsave={() => void save()} onclose={() => (draft.chosen = undefined)} />
      {/key}
    </aside>
  {/if}
{:else if draft}
  <main class="flex h-full min-w-0 flex-1 flex-col">
    <header class="flex flex-none items-center gap-2 px-3 pt-2 pb-3">
      <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={FLOWS} />
      <FlowName {draft} onsave={() => void save()} />
      {@render versions()}
    </header>
    <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-4 pb-4">
      {#if draft.saving.failure}<Alert>{draft.saving.failure}</Alert>{/if}
      {@render cards()}
      {#if begins}<div class="flex-none">{@render start()}</div>{/if}
      <PathList {workspace} steps={draft.steps} {run} chosen={draft.chosen} onchoose={(index) => (draft.chosen = draft.chosen === index ? undefined : index)} {panel} />
      {#if changes && draft.steps.length < MOST_STEPS}
        <Button class="h-11 flex-none border border-dashed border-outline" onclick={() => put(main?.id)}>{t.flows.more}</Button>
      {/if}
    </div>
    <footer class="flex flex-none flex-wrap items-center gap-2 px-4 pt-2 pb-3">{@render actions(draft, changes)}</footer>
  </main>
{:else}
  <SectionPage app="fluxos" back={APPS} aside={add}>
    <div class="flex flex-col gap-4">
      {#if flows}
        <FlowList {workspace} flows={ordered} {routines} />
        {@render ready()}
      {/if}
    </div>
  </SectionPage>
{/if}

{#if draft}<Unsaved dirty={draft.dirty} />{/if}
{#if starting}
  <RunDialog
    flowId={starting}
    onclose={() => (starting = undefined)}
    oneach={() => {
      listing = starting
      starting = undefined
    }}
  />
{/if}
{#if listing}
  {#await forEachDialog() then { default: ForEachDialog }}<ForEachDialog flowId={listing} onclose={() => (listing = undefined)} />{/await}
{/if}
{#if remembering && draft}
  {#await versionsDialog() then { default: VersionsDialog }}
    <VersionsDialog
      flowId={draft.id}
      name={draft.name}
      onclose={() => (remembering = false)}
      onrestored={(list) => {
        latest(list)
        restored += 1
      }}
    />
  {/await}
{/if}
