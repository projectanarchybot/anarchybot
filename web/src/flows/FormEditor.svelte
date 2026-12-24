<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Flow, FlowForm, FlowFormPlan, FlowFormQuestion, FormQuestion, Workspace } from '../lib/protocol'
  import { newConversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import Switch from '../ui/Switch.svelte'
  import { dragged } from '../folders/drag'
  import QuestionDialog from './QuestionDialog.svelte'

  type Props = {
    workspace: Workspace
    flow: Pick<Flow, 'id' | 'name'>
    /** As the server has it now. */
    shown: FlowForm
    onchange: (latest: FlowForm) => void
    onclose: () => void
  }
  let { workspace, flow, shown, onchange, onclose }: Props = $props()

  /** As the server holds them. */
  const MOST_QUESTIONS = 12
  const CEILINGS = [5, 10, 20, 50, 100, 200]
  const moved = dragged('application/x-anarchy-question')

  const app = useApp()
  const asking = new Asking()
  const titleId = $props.id()

  /** The question being changed, or one more than the last for a new one. */
  let editing = $state<number>()
  let naming = $state.raw<Pick<FlowFormPlan, 'title' | 'line'>>()
  let renewing = $state(false)

  // Until there is one, what a new one would be.
  const plan = $derived<FlowFormPlan>(shown.form ?? { title: flow.name.slice(0, 80), line: '', questions: [], perDay: 20 })
  const main = $derived(app.assistantId ? app.agent(app.assistantId) : undefined)
  const ceilings = $derived([...new Set([...CEILINGS, plan.perDay])].sort((a, b) => a - b))
  const preview = $derived(`/form-preview/${encodeURIComponent(workspace.project?.id ?? '')}/${encodeURIComponent(flow.id)}`)
  const kindOf = (question: FormQuestion) => {
    const kind = question.kind === 'choice' ? t.flowForm.choiceOf(question.options?.length ?? 0) : t.flowForm.kinds[question.kind]
    return question.required ? t.flowForm.neededToo(kind) : kind
  }

  const send = (question: FlowFormQuestion) => asking.run(async () => onchange(await app.ask(question)))

  const save = (change: Partial<FlowFormPlan>) => send({ type: 'putFlowForm', id: flow.id, form: { ...plan, ...change } })

  function put(question: FormQuestion, at: number) {
    editing = undefined
    void save({ questions: at < plan.questions.length ? plan.questions.with(at, question) : [...plan.questions, question] })
  }

  function move(from: number, to: number) {
    if (from === to || to < 0 || to >= plan.questions.length) return
    const questions = [...plan.questions]
    questions.splice(to, 0, ...questions.splice(from, 1))
    if (editing === from) editing = to
    void save({ questions })
  }

  const take = (at: number) => void save({ questions: plan.questions.toSpliced(at, 1) })

  function arrows(event: KeyboardEvent, at: number) {
    const step = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0
    if (step === 0) return
    event.preventDefault()
    move(at, at + step)
  }
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <div class="flex min-h-0 flex-col gap-4 overflow-y-auto p-6 max-mid:px-5">
    <h2 class="text-20 font-semibold" id={titleId}>
      <button type="button" class="text-left [overflow-wrap:anywhere]" onclick={() => (naming = { title: plan.title, line: plan.line })}>
        {plan.title}<span class="sr-only">. {t.flowForm.titleAndLine}</span>
      </button>
    </h2>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if plan.questions.length === 0}
      <p class="text-muted">{t.flowForm.none}</p>
      {#if main}<a class="font-medium text-blue-ink underline" href={newConversationHref(main.id)}>{t.flowForm.tell(main.name)}</a>{/if}
    {:else}
      <ul class="flex flex-col gap-2.5">
        {#each plan.questions as question, at (at)}
          <li
            class="flex min-h-14 items-center gap-1.5 rounded-2xl bg-field py-1 pr-2 pl-1.5"
            draggable="true"
            ondragstart={(event) => moved.carry(event, String(at))}
            {@attach moved.takes((from) => move(Number(from), at))}
          >
            <button
              type="button"
              class="flex h-10 w-7 flex-none cursor-grab items-center justify-center rounded-lg text-muted"
              aria-label={t.flowForm.move(question.label)}
              onkeydown={(event) => arrows(event, at)}
            >
              <Icon name={more.grip} />
            </button>
            <button type="button" class="flex min-h-12 min-w-0 flex-1 flex-col justify-center text-left" onclick={() => (editing = at)}>
              <span class="truncate leading-5 font-semibold">{question.label}</span>
              <span class="text-13 leading-4.5 text-muted">{kindOf(question)}</span>
            </button>
            <IconButton icon="x" label={t.flowForm.take(question.label)} look="muted" iconSize={16} onclick={() => take(at)} />
          </li>
        {/each}
      </ul>
    {/if}
    {#if plan.questions.length < MOST_QUESTIONS}
      <Button class="flex h-11 flex-none items-center justify-center gap-2 border border-line" onclick={() => (editing = plan.questions.length)}>
        <Icon name="plus" />{t.flowForm.newQuestion}
      </Button>
    {/if}

    {#if shown.link}
      <div class="flex flex-col gap-1.5">
        <span class="flex items-center justify-between gap-2">
          <span class="font-medium" id="{titleId}-link">{t.flowForm.link}</span>
          <Button look="quiet" class="h-6 text-13" onclick={() => (renewing = true)}>{t.flowForm.otherLink}</Button>
        </span>
        <div class="flex h-12 items-center gap-2 rounded-[14px] border border-outline bg-field pr-1 pl-4">
          <input class="min-w-0 flex-1 truncate bg-transparent" readonly value={shown.link.replace(/^https?:\/\//, '')} aria-labelledby="{titleId}-link" />
          <CopyButton text={shown.link} label={t.flowForm.copyLink} />
        </div>
      </div>
    {:else if !shown.linkable}
      <p class="text-13 text-muted">{t.flowForm.onlyHere}</p>
    {/if}

    {#if shown.form}
      <div class="flex min-h-12 items-center gap-3">
        <span class="flex min-w-0 flex-1 flex-col items-start">
          <span class="leading-5 font-medium">{t.flowForm.receiving}</span>
          <select
            class="h-6 cursor-pointer appearance-none bg-transparent text-13 text-muted"
            aria-label={t.flowForm.atMost(plan.perDay)}
            value={String(plan.perDay)}
            onchange={(event) => void save({ perDay: Number(event.currentTarget.value) })}
          >
            {#each ceilings as ceiling (ceiling)}<option value={String(ceiling)}>{t.flowForm.atMost(ceiling)}</option>{/each}
          </select>
        </span>
        <Switch
          aria-label={t.flowForm.receiving}
          disabled={!shown.receiving && plan.questions.length === 0}
          bind:checked={() => shown.receiving, (on) => void send({ type: 'switchFlowForm', id: flow.id, on })}
        />
      </div>
      <div class="flex flex-none items-center justify-end gap-2">
        <a class="flex h-10 items-center rounded-full px-4 font-medium text-muted" href={preview} target="_blank" rel="noopener">{t.flowForm.preview}</a>
        {#if shown.link}<CopyButton text={shown.link} label={t.flowForm.copyLink} strong />{/if}
      </div>
    {/if}
  </div>
</Modal>

{#if editing !== undefined}
  {const at = $derived(editing)}
  <QuestionDialog
    question={plan.questions[at]}
    onput={(question) => put(question, at)}
    onmove={at < plan.questions.length ? (step) => move(at, at + step) : undefined}
    onclose={() => (editing = undefined)}
  />
{/if}
{#if naming}
  <Dialog
    title={t.flowForm.titleAndLine}
    submitLabel={t.form.save}
    width={420}
    onclose={() => (naming = undefined)}
    onsubmit={() => {
      if (naming) void save(naming)
      naming = undefined
    }}
  >
    <div class="flex flex-col gap-4">
      <Field label={t.flowForm.title}>
        {#snippet children(field)}
          <input class="control h-12" required maxlength="80" value={naming!.title} oninput={(event) => (naming = { ...naming!, title: event.currentTarget.value })} {...field} />
        {/snippet}
      </Field>
      <Field label={t.flowForm.line}>
        {#snippet children(field)}
          <input class="control h-12" maxlength="200" value={naming!.line} oninput={(event) => (naming = { ...naming!, line: event.currentTarget.value })} {...field} />
        {/snippet}
      </Field>
    </div>
  </Dialog>
{/if}
{#if renewing}
  <Confirm
    icon="retry"
    title={t.flowForm.otherLinkTitle}
    text={t.flowForm.otherLinkText}
    confirmLabel={t.flowForm.otherLink}
    onconfirm={() => {
      renewing = false
      void send({ type: 'newFlowFormLink', id: flow.id })
    }}
    oncancel={() => (renewing = false)}
  />
{/if}
