<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Seldom opened.
  const formEditor = lazy(() => import('./FormEditor.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Flow, FlowForm, Routine, Workspace } from '../lib/protocol'
  import { NEW_ROUTINE_ID, newId, routineHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { handed, newPlan } from '../routines/plan'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import Modal from '../ui/Modal.svelte'

  /** `routine`: the one that starts the flow at its hour, when one does. */
  type Props = { workspace: Workspace; flow: Pick<Flow, 'id' | 'name'>; routine?: Routine }
  let { workspace, flow, routine }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const titleId = $props.id()

  let form = $state.raw<FlowForm>()
  let choosing = $state(false)
  let editing = $state(false)

  $effect(() => {
    void workspace.flowsRev
    const id = flow.id
    app.ask({ type: 'flowForm', id }).then(
      (latest) => (form = latest),
      () => {},
    )
  })

  // What another flow answered late is not this one's.
  const own = $derived(form?.flowId === flow.id ? form : undefined)
  const now = $derived(own?.receiving ? 'form' : routine ? 'hour' : 'hand')
  const ways = $derived([
    { key: 'hand', icon: 'hand', color: 'blue', name: t.flowForm.byHand, help: t.flowForm.byHandHelp, choose: () => void byHand() },
    { key: 'hour', icon: 'alarmClock', color: 'orange', name: t.flowForm.atHour, help: t.flowForm.atHourHelp, choose: () => void atHour() },
    { key: 'form', icon: 'listChecks', color: 'green', name: t.flowForm.byForm, help: t.flowForm.byFormHelp, choose: byForm },
  ] as const)
  const chosen = $derived(ways.find((one) => one.key === now)!)
  const said = $derived(now === 'form' ? t.flowForm.form : chosen.name)

  /** The form stops receiving before the flow starts another way. */
  async function stopForm(): Promise<boolean> {
    if (!own?.receiving) return true
    return asking.run(async () => (form = await app.ask({ type: 'switchFlowForm', id: flow.id, on: false })))
  }

  async function byHand() {
    if (!(await stopForm())) return
    // A routine is turned off where it is, never from here without a word.
    if (routine) location.hash = routineHref(routine.id)
    choosing = false
  }

  async function atHour() {
    if (!(await stopForm())) return
    choosing = false
    if (routine) {
      location.hash = routineHref(routine.id)
      return
    }
    handed.plan = { ...newPlan(workspace, newId()), name: flow.name, flowId: flow.id }
    location.hash = routineHref(NEW_ROUTINE_ID)
  }

  function byForm() {
    choosing = false
    editing = true
  }
</script>

<button
  type="button"
  class="flex h-11 w-full items-center justify-center gap-2 rounded-full surface px-3 font-medium"
  aria-haspopup="dialog"
  aria-label="{t.flowForm.starts}: {said}"
  onclick={() => (choosing = true)}
>
  <Icon name={chosen.icon} color={chosen.color} size={24} />
  <span class="truncate">{said}</span>
</button>

{#if choosing}
  <Modal labelledby={titleId} width={420} onclose={() => (choosing = false)}>
    <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto p-5">
      <h2 class="sr-only" id={titleId}>{t.flowForm.starts}</h2>
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      {#each ways as way (way.key)}
        <button
          type="button"
          class={['flex min-h-16 flex-none items-center gap-3 rounded-[18px] px-3.5 text-left', way.key === now ? 'bg-blue-soft inset-ring-2 inset-ring-blue' : 'inset-ring inset-ring-line']}
          aria-pressed={way.key === now}
          onclick={way.choose}
        >
          <Icon name={way.icon} color={way.color} size={36} />
          <span class="flex min-w-0 flex-col">
            <span class="leading-5 font-semibold">{way.name}</span>
            <span class="text-13 leading-4.5 text-muted">{way.help}</span>
          </span>
        </button>
      {/each}
      <p class="text-13 text-muted">{t.flowForm.unseen}</p>
    </div>
  </Modal>
{/if}
{#if editing && own}
  {#await formEditor() then { default: FormEditor }}
    <FormEditor {workspace} {flow} shown={own} onchange={(latest) => (form = latest)} onclose={() => (editing = false)} />
  {/await}
{/if}
