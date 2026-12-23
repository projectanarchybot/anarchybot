<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { Refusal, type Approval, type Question } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  type Props = {
    approval: Approval
    refuseLabel: string
    submitLabel: string
    /** What answering the form sends: it goes to the page, never to the conversation. */
    written: () => Question
    children: Snippet
  }
  let { approval, refuseLabel, submitLabel, written, children }: Props = $props()

  const app = useApp()
  let sent = $state(false)
  let failure = $state<string>()

  const said = (error: unknown): string => {
    const reason = error instanceof Refusal ? error.reason : undefined
    return reason === 'changed' ? t.sites.notPaid : reason === 'invalid' ? t.sites.unwritten : why(error)
  }

  function send(question: Question) {
    if (sent || approval.answer) return
    sent = true
    failure = undefined
    app.ask(question).catch((error: unknown) => {
      sent = false
      failure = said(error)
    })
  }
</script>

<form
  class="flex flex-col gap-3.5"
  onsubmit={(event) => {
    event.preventDefault()
    send(written())
  }}
>
  {#if failure}<Alert>{failure}</Alert>{/if}
  {@render children()}
  <div class="flex items-center justify-between gap-2">
    <Button look="quiet" class="h-11 px-4.5" data-safe inert={sent} onclick={() => send({ type: 'answer', approvalId: approval.id, answer: 'refuse' })}>
      {refuseLabel}
    </Button>
    <Button look="strong" class="h-11 px-4.5" type="submit" aria-busy={sent}>{submitLabel}</Button>
  </div>
</form>
