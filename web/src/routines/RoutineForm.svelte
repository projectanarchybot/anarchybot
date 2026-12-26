<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { accepted } from '../flows/flow'
  import ModelDialog from '../inside/ModelDialog.svelte'
  import { effortName, modelGroups } from '../lib/page-agents'
  import type { CallAddress, FilledForm, Flow, FolderChange, ListFolder, Routine, RoutinePlan, Routines, Workspace } from '../lib/protocol'
  import { newId, routineHref, ROUTINES } from '../lib/route'
  import { t } from '../lib/page-texts'
  import WriteCard from '../automations/WriteCard.svelte'
  import Filing, { filingItems, type Asked } from '../folders/Filing.svelte'
  import AgentToggles from '../ui/AgentToggles.svelte'
  import BotOptions from '../ui/BotOptions.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import SideForm from '../ui/SideForm.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import CallSecret from './CallSecret.svelte'
  import Learned from './Learned.svelte'
  import { newPlan, planOf, withRules } from './plan'
  import RoutineCalls from './RoutineCalls.svelte'
  import RoutineRules from './RoutineRules.svelte'
  import RunList from './RunList.svelte'
  import WatchFields from './WatchFields.svelte'
  import WhenPicker from './WhenPicker.svelte'

  type Props = {
    workspace: Workspace
    /** Absent for a new one. */
    routine?: Routine
    /** What a new one begins with, taken from an example. */
    example?: RoutinePlan
    public: boolean
    /** The address just made, which the page keeps while this routine is the one open. */
    address?: CallAddress
    onaddress: (id: string, address: CallAddress) => void
    onchange: (routines: Routines) => void
    onduplicate: (routine: Routine) => void
    folders: ListFolder[]
    onfolders: (change: FolderChange) => void
  }
  let { workspace, routine, example, public: reachable, address, onaddress, onchange, onduplicate, folders, onfolders }: Props = $props()

  /** A routine is of this many bots at most: the first and these. */
  const MOST_OTHERS = 5

  /** What to do when the run before is still going; waiting is what is not said. */
  const OVERLAPS = ['wait', 'skip', 'together'] as const

  const app = useApp()
  let filing = $state<Asked>()
  const computer = $derived(computerSaid(app.workspace))
  const saving = new Asking()

  /** As the server has it, or as a new one starts. The page makes another form for another routine. */
  // svelte-ignore state_referenced_locally
  let saved = $state.raw<RoutinePlan>(withRules(routine ? planOf(routine) : (example ?? newPlan(workspace, newId()))))
  // svelte-ignore state_referenced_locally
  let draft = $state<RoutinePlan>(structuredClone(saved))
  let replacing = $state(false)
  let flows = $state.raw<Flow[]>([])

  const runsFlow = $derived(draft.flowId !== undefined)
  $effect(() => {
    void workspace.flowsRev
    app.ask({ type: 'flows' }).then(
      (latest) => (flows = accepted(latest)),
      () => {},
    )
  })

  function choose(target: 'agent' | 'flow') {
    if (target === 'flow') {
      draft.flowId = flows[0]?.id ?? ''
      // A flow always tells how it ended, and is of the bots of its steps.
      draft.onlyNews = undefined
      draft.remember = undefined
      draft.also = undefined
    } else delete draft.flowId
  }

  /** Whether the choosing of other bots is open, with none chosen yet. */
  // svelte-ignore state_referenced_locally
  let several = $state(saved.also !== undefined)

  const agent = $derived(app.agent(draft.agentId))
  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved))
  let choosingModel = $state(false)
  /** The one of its own as the list of models names it, and whether it is still in that list. */
  const ownModel = $derived.by(() => {
    const own = draft.model
    if (!own) return undefined
    const options = modelGroups(workspace).flatMap((group) => group.options)
    const found = options.find((one) => one.engine === own.engine && one.model === own.model)
    // Which models Codex has is not known until it has told.
    const unknown = own.engine === 'codex' && !own.model.startsWith('@') && workspace.models.codex.length === 0
    const label = found?.label ?? own.model.replace(/^@[^:]*:/, '')
    return { label: own.effort ? `${label}, ${effortName(own.effort).toLowerCase()}` : label, gone: !found && !unknown }
  })
  const callable = $derived(routine !== undefined && saved.when.kind === 'call')

  async function makeAddress() {
    replacing = false
    const id = draft.id
    await saving.run(async () => onaddress(id, await app.ask({ type: 'newCallAddress', id })))
  }

  function fill(form: FilledForm) {
    if (form.kind !== 'routine') return
    const { name, agentId, task, when, also, missed, remember, perDay, onlyNews } = form
    delete draft.flowId
    Object.assign(draft, { name, agentId, task, when, also: also?.length ? also : undefined, missed, perDay, remember: remember || undefined, onlyNews: onlyNews || undefined })
    several = draft.also !== undefined
  }

  async function save(): Promise<boolean> {
    const plan = $state.snapshot(draft)
    plan.name = plan.name.trim()
    // The switch of the list may have changed it meanwhile.
    // A copy begins off.
    plan.on = routine?.on ?? example?.on ?? true
    plan.also = plan.also?.filter((id) => id !== plan.agentId)
    if (!plan.also?.length) delete plan.also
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
    const done = await saving.run(async () => onchange(await app.ask({ type: 'removeRoutine', id: draft.id })))
    if (!done) return
    // Nothing left to keep from being lost.
    saved = $state.snapshot(draft)
    location.replace(ROUTINES)
  }
</script>

<SideForm
  label={saved.name || t.routinesPage.add}
  nameLabel={t.routinesPage.name}
  bind:name={draft.name}
  list={ROUTINES}
  failure={saving.failure}
  busy={saving.busy}
  {dirty}
  blocked={!runsFlow && draft.agentId === ''}
  onsave={() => void save()}
  run={routine && { label: t.routinesPage.runNow, chosen: () => void runNow() }}
  removal={routine && { name: saved.name, text: t.routinesPage.removeText, confirmed: () => void remove() }}
  menu={routine && [
    ...(app.participates ? [{ name: t.routinesPage.duplicate, icon: more.copy, chosen: () => onduplicate(routine) }] : []),
    // What is watched has a card of its own, outside the folders.
    ...(routine.watch ? [] : filingItems(folders, routine.id, onfolders, (what) => (filing = what))),
  ]}
>
  {#if routine?.learned}<Learned {routine} {onchange} />{/if}
  {#if !routine && !draft.watch && app.participates}<WriteCard what="routine" onuse={fill} />{/if}
  <!-- A watch is told by a bot: it runs no flow. -->
  {#if !draft.watch}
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
  {:else if draft.check}
    <WatchFields bind:draft />
  {/if}
  {#if runsFlow}
    <label class="flex flex-col gap-2 font-medium">
      {t.routinesPage.flow}
      <Select class="font-normal" value={draft.flowId ?? ''} onchoose={(id) => (draft.flowId = id)}>
        {#each flows as one (one.id)}
          <option value={one.id}>{one.paused ? t.routinesPage.pausedFlow(one.name) : one.name}</option>
        {:else}
          <option value="">{t.routinesPage.noFlows}</option>
        {/each}
      </Select>
    </label>
  {:else}
    <div class="flex flex-col gap-2">
      <span class="font-medium" aria-hidden="true">{t.routinesPage.who}</span>
      <span class="relative">
        {#if draft.agentId}<span class="pointer-events-none absolute top-2.5 left-3 z-10"><Bot {agent} size={28} /></span>{/if}
        <Select class={draft.agentId ? 'w-full [&_select]:pl-13!' : 'w-full'} aria-label={t.routinesPage.who} value={draft.agentId} onchoose={(id) => (draft.agentId = id)}>
          <BotOptions agents={workspace.agents} chosen={draft.agentId} />
        </Select>
      </span>
    </div>
    <!-- A watch is of one bot. -->
    {#if !draft.watch}
      <SwitchLine
        name={t.routinesPage.several}
        help={t.routinesPage.severalHelp}
        largerHelp
        get={() => several}
        set={(on) => {
          several = on
          if (!on) draft.also = undefined
        }}
      />
      {#if several}
        <AgentToggles
          label={t.routinesPage.others}
          except={draft.agentId}
          most={MOST_OTHERS}
          bind:agentIds={() => draft.also ?? [], (ids) => (draft.also = ids.length ? ids : undefined)}
        />
      {/if}
    {/if}
    {#if draft.agentId}
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{t.inside.model}</span>
        <button
          type="button"
          class="control flex h-12 items-center justify-between gap-3 text-left"
          aria-haspopup="dialog"
          aria-label="{t.inside.model}: {ownModel?.label ?? t.inside.sameAsBot}"
          onclick={() => (choosingModel = true)}
        >
          <span class="truncate first-letter:uppercase">{ownModel?.label ?? t.inside.sameAsBot}</span>
          <Icon name="chevronDown" size={16} class="flex-none text-muted" />
        </button>
        {#if ownModel?.gone}<p class="text-13 text-orange-ink">{t.inside.modelGone}</p>{/if}
      </div>
    {/if}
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
      {#if !reachable}<p class="text-13 text-orange-ink">{t.routinesPage.onlyHereAt(computer.this)}</p>{/if}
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
  <RoutineRules {workspace} bind:draft />
  <details open={saved.overlap !== undefined}>
    <summary class="flex h-11 cursor-pointer list-none items-center gap-2 font-medium [&::-webkit-details-marker]:hidden">
      <span class="flex-1">{t.routinesPage.moreOptions}</span>
      <Icon name="chevronDown" class="text-muted" />
    </summary>
    <fieldset class="flex flex-col gap-2">
      <legend class="mb-2 font-medium">{t.routinesPage.overlap}</legend>
      {#each OVERLAPS as way (way)}
        {const chosen = $derived((draft.overlap ?? 'wait') === way)}
        <label class={['relative flex items-center gap-3 rounded-2xl border bg-field p-3', chosen ? 'border-blue' : 'border-transparent']}>
          <input
            type="radio"
            class="absolute inset-0 cursor-pointer appearance-none rounded-2xl"
            name="overlap"
            checked={chosen}
            onchange={() => (draft.overlap = way === 'wait' ? undefined : way)}
          />
          <span class="pointer-events-none relative flex min-w-0 flex-1 flex-col">
            <span class="font-medium">{t.routinesPage.overlapWays[way].name}</span>
            <span class="text-13 text-muted">{t.routinesPage.overlapWays[way].help}</span>
          </span>
          {#if chosen}<Icon name="check" size={18} class="relative flex-none text-blue-ink" />{/if}
        </label>
      {/each}
    </fieldset>
  </details>
  {#snippet after()}
    {#if callable && routine}<RoutineCalls {workspace} id={routine.id} />{/if}
    {#if routine && routine.runs.length > 0}
      <section class="flex flex-col gap-1">
        <h2 class="font-medium">{t.routinesPage.latest}</h2>
        <RunList runs={routine.runs} />
      </section>
    {/if}
  {/snippet}
</SideForm>

{#if choosingModel}
  <ModelDialog
    agentId={draft.agentId}
    name={draft.name.trim() || agent.name}
    own={{
      model: draft.model,
      onpick: (model) => {
        // Another level of the same model is picked without closing what it is picked in.
        const stays = model !== undefined && model.engine === draft.model?.engine && model.model === draft.model.model
        draft.model = model
        choosingModel = stays
      },
    }}
    onclose={() => (choosingModel = false)}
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

{#if routine}<Filing bind:asked={filing} {folders} id={routine.id} onchange={onfolders} />{/if}
