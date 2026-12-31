<script lang="ts">
  import { choosable } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import type { Automation, AutomationPlan, Automations, CallAddress, FilledForm, Workspace, FolderChange, ListFolder } from '../lib/protocol'
  import { AUTOMATIONS, automationHref, conversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { engineName } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Select from '../ui/Select.svelte'
  import Switch from '../ui/Switch.svelte'
  import Unsaved from '../ui/Unsaved.svelte'
  import Block from './Block.svelte'
  import GatherBlock from './GatherBlock.svelte'
  import OnlyIfBlock from './OnlyIfBlock.svelte'
  import PastDialog from './PastDialog.svelte'
  import { planOf } from './plan'
  import RunsDialog from './RunsDialog.svelte'
  import StepBlock from './StepBlock.svelte'
  import WhenBlock from './WhenBlock.svelte'
  import WriteCard from './WriteCard.svelte'
  import { moment, reasonOf } from './words'
  import Filing, { filingItems, type Asked } from '../folders/Filing.svelte'
  import RowMenu from '../ui/RowMenu.svelte'

  type Props = {
    workspace: Workspace
    /** Absent for a new one, which starts from `start`. */
    automation?: Automation
    start: AutomationPlan
    /** What of the person's an automation can listen to. */
    own: Pick<Automations, 'watches' | 'places'>
    /** The address just made, which the page keeps while this automation is the one open. */
    address?: CallAddress
    onaddress: (id: string, address: CallAddress) => void
    onchange: (automations: Automations) => void
    folders: ListFolder[]
    onfolders: (change: FolderChange) => void
  }
  let { workspace, automation, start, own, address, onaddress, onchange, folders, onfolders }: Props = $props()

  const app = useApp()
  const saving = new Asking()
  const words = $derived(t.automations)

  /** As the server has it, or as a new one starts. The page makes another editor for another automation. */
  // svelte-ignore state_referenced_locally
  let saved = $state.raw<AutomationPlan>(automation ? planOf(automation) : start)
  // svelte-ignore state_referenced_locally
  let draft = $state<AutomationPlan>(structuredClone(saved))
  let removing = $state(false)
  let filing = $state<Asked>()
  let showing = $state(false)
  /** The plan being looked at with what already happened. */
  let looked = $state.raw<AutomationPlan>()
  /** The conversation where a test is being said. */
  let testedIn = $state<string>()

  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(saved))
  const first = $derived(app.agent(draft.steps[0]?.agentId ?? ''))
  const latest = $derived(automation?.runs[0])
  /** Some step of an example still waits for the person to say which bot does it. */
  const unchosen = $derived(draft.steps.some((step) => step.agentId === ''))
  /** The switch of one that exists takes effect at once; of a new one, when it is saved. */
  const on = $derived(automation ? automation.on : draft.on)

  const change = (asked: () => Promise<Automations>) => saving.run(async () => onchange(await asked()))

  function fill(form: FilledForm) {
    if (form.kind === 'automation') draft = { ...form.plan, id: draft.id }
  }

  async function save() {
    const plan = $state.snapshot(draft)
    plan.name = plan.name.trim()
    plan.on = on
    const needsAddress = plan.event === 'call' && (automation === undefined || saved.event !== 'call')
    if (!(await change(() => app.ask({ type: 'putAutomation', automation: plan })))) return
    saved = structuredClone(plan)
    draft = plan
    if (needsAddress) await makeAddress()
    if (automation === undefined) location.replace(automationHref(plan.id))
  }

  async function makeAddress() {
    const id = draft.id
    await saving.run(async () => onaddress(id, await app.ask({ type: 'newCallAddress', id })))
  }

  async function test() {
    const conversationId = newId()
    testedIn = undefined
    if (await saving.run(() => app.ask({ type: 'testAutomation', automation: $state.snapshot(draft), conversationId }))) testedIn = conversationId
  }

  function turn(value: boolean) {
    if (automation) {
      const { id } = automation
      void change(() => app.ask({ type: 'setAutomation', id, on: value }))
    } else draft.on = value
  }

  async function remove() {
    removing = false
    if (!(await change(() => app.ask({ type: 'removeAutomation', id: draft.id })))) return
    // Nothing left to keep from being lost.
    saved = $state.snapshot(draft)
    location.replace(AUTOMATIONS)
  }

  function changeCondition() {
    looked = undefined
    draft.onlyIf ??= { kind: 'sentence', text: '' }
  }

  function addStep() {
    draft.steps.push({ agentId: choosable(workspace.agents)[0]?.id ?? '', task: '', wait: false })
  }
</script>

<svelte:element this={narrow.current ? 'main' : 'section'} aria-label={saved.name || words.add} class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden max-mid:h-full mid:rounded-[24px] mid:surface">
  <form
    class="flex min-h-0 flex-1 flex-col"
    onsubmit={(event) => {
      event.preventDefault()
      void save()
    }}
  >
    <header class="flex min-h-19 flex-none flex-wrap items-center gap-2.5 px-6 py-2 max-mid:px-3">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={AUTOMATIONS} />{/if}
      <div class="flex min-w-40 flex-1 flex-col">
        <input
          class="w-full min-w-0 rounded-md bg-transparent text-18 font-semibold placeholder:text-muted"
          aria-label={words.name}
          placeholder={words.name}
          autocomplete="off"
          required
          disabled={!app.participates}
          bind:value={draft.name}
        />
        {#if automation && automation.times > 0 && automation.lastAt !== undefined}
          <button type="button" class="min-h-6 text-left text-13 text-muted max-mid:min-h-11" onclick={() => (showing = true)}>
            {words.ran(automation.times, moment(automation.lastAt, now()))}
          </button>
        {:else}
          <p class="text-13 text-muted">{words.never}</p>
        {/if}
        {#if latest?.state === 'failed'}<p class="text-13 text-red-ink">{words.failedLast(reasonOf(latest, engineName(first, app.workspace)))}</p>{/if}
      </div>
      {#if automation && !automation.proposed}
        <RowMenu label={t.arrange.more(saved.name)} size={44} items={filingItems(folders, automation.id, onfolders, (what) => (filing = what))} />
      {/if}
      {#if app.participates}
        {#if automation?.proposed}
          <Button class="h-10 px-4.5 max-mid:h-11" onclick={() => void remove()}>{words.refuse}</Button>
          <Button look="strong" class="h-10 px-4.5 max-mid:h-11" onclick={() => turn(true)}>{words.accept}</Button>
        {:else}
          <label class="flex items-center gap-2.5 font-medium">
            {words.on}
            <Switch checked={on} onchange={(event) => turn(event.currentTarget.checked)} />
          </label>
        {/if}
      {/if}
    </header>

    <div class="flex min-h-0 flex-1 flex-col items-center overflow-y-auto bg-window px-6 py-6 max-mid:px-3 max-mid:py-4">
      <!-- Centered while it fits, and from the top once it does not. -->
      <div class="my-auto flex w-full max-w-165 flex-col items-center">
        {#if saving.failure}<Alert class="mb-4 w-full">{saving.failure}</Alert>{/if}
        {#if automation?.proposed}<p class="mb-4 w-full text-muted">{words.proposed}{automation.replaces ? ` ${words.replaces(automation.replaces)}` : ''}</p>{/if}
        {#if automation?.off}<p class="mb-4 w-full rounded-[14px] bg-orange-soft px-4 py-3 text-orange-ink">{words.off[automation.off]}</p>{/if}
        {#if !automation && app.participates}<div class="mb-6 flex w-full flex-col"><WriteCard what="automation" onuse={fill} /></div>{/if}
        <fieldset class="contents" disabled={!app.participates}>
          <ol class="flex w-full flex-col [&>li+li]:relative [&>li+li]:mt-6 [&>li+li]:before:absolute [&>li+li]:before:-top-6.5 [&>li+li]:before:left-1/2 [&>li+li]:before:h-6 [&>li+li]:before:w-0.75 [&>li+li]:before:-translate-x-1/2 [&>li+li]:before:bg-outline">
            <WhenBlock
              {draft}
              {workspace}
              {own}
              saved={automation !== undefined && saved.event === 'call'}
              {address}
              onaddress={() => void makeAddress()}
              onremove={automation && app.participates ? () => (removing = true) : undefined}
            />
            {#if draft.onlyIf || draft.with?.subject !== undefined}<OnlyIfBlock {draft} />{/if}
            {#if draft.gather}<GatherBlock {draft} />{/if}
            {#each draft.steps as _, at (at)}
              <StepBlock {draft} {at} {workspace} />
            {/each}
            <Block label={words.before} tone="blue" icon="hand">
              <span>{words.ask}</span>
              <Select look="word" aria-label={words.ask} value={draft.ask} onchoose={(ask) => (draft.ask = ask as AutomationPlan['ask'])}>
                {#each Object.entries(words.asks) as [ask, name] (ask)}
                  <option value={ask}>{name}</option>
                {/each}
              </Select>
            </Block>
          </ol>
          {#if app.participates}
            <div class="mt-4.5 flex flex-wrap justify-center gap-2">
              <Button class="flex h-10 items-center gap-2 px-4 max-mid:h-11" onclick={addStep}><Icon name="plus" size={16} />{words.addStep}</Button>
              {#if !draft.onlyIf && !draft.missing}
                <Button class="flex h-10 items-center gap-2 px-4 max-mid:h-11" onclick={() => (draft.onlyIf = { kind: 'sentence', text: '' })}>
                  <Icon name="plus" size={16} />{words.addCondition}
                </Button>
              {/if}
            </div>
          {/if}
        </fieldset>
      </div>
    </div>

    {#if app.participates}
      <footer class="@container flex min-h-21 flex-none flex-wrap items-center gap-3 px-6 py-3 max-mid:justify-end max-mid:px-3">
        {#if draft.steps[0]?.agentId}<span class="flex max-mid:hidden"><Bot agent={first} size={40} state="listening" /></span>{/if}
        <p class="min-w-50 flex-1 text-muted max-mid:basis-full" role="status">
          {#if testedIn}
            {words.tested} <a class="font-medium text-blue-ink underline" href={conversationHref(testedIn)}>{words.see}</a>
          {:else}
            {words.testNote}
          {/if}
        </p>
        <!-- Where it does not fit beside them, it goes above, so that testing and saving stay where they were. -->
        <span class="flex justify-end @max-[44rem]:order-first @max-[44rem]:basis-full">
          <Button class="h-11 px-4.5" onclick={() => (looked = $state.snapshot(draft))}>{words.past}</Button>
        </span>
        <Button class="h-11 px-4.5" disabled={unchosen} onclick={() => void test()}>{words.test}</Button>
        <Button look="strong" class="h-11 px-4.5" type="submit" aria-busy={saving.busy} disabled={unchosen}>{t.form.save}</Button>
      </footer>
    {/if}
  </form>
</svelte:element>

<Unsaved {dirty} />
{#if showing && automation}
  <RunsDialog {automation} engine={engineName(first, app.workspace)} onclose={() => (showing = false)} />
{/if}
{#if looked}
  <PastDialog plan={looked} onclose={() => (looked = undefined)} onchange={looked.missing ? undefined : changeCondition} />
{/if}
{#if removing}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(saved.name)}
    text={words.removeText}
    confirmLabel={words.remove}
    onconfirm={() => void remove()}
    oncancel={() => (removing = false)}
  />
{/if}

{#if automation}<Filing bind:asked={filing} {folders} id={automation.id} onchange={onfolders} />{/if}
