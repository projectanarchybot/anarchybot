<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { Refusal, type Approval, type Question } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import HoldButton from '../ui/HoldButton.svelte'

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
  let form = $state<HTMLFormElement>()
  const held = $derived(approval.weight === 'hold')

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

<!-- Where the button is held, Enter in a field sends nothing. -->
<form
  class="flex flex-col gap-3.5"
  bind:this={form}
  onsubmit={(event) => {
    event.preventDefault()
    if (!held) send(written())
  }}
>
  {#if failure}<Alert>{failure}</Alert>{/if}
  {@render children()}
  <div class="flex items-center justify-between gap-2">
    <Button look="quiet" class="h-11 px-4.5" data-safe inert={sent} onclick={() => send({ type: 'answer', approvalId: approval.id, answer: 'refuse' })}>
      {refuseLabel}
    </Button>
    {#if held}
      <HoldButton
        class="h-11 flex-1"
        label={t.hold.pay}
        working={t.hold.paying}
        phase={sent ? 'busy' : 'idle'}
        busyLabel={t.sendingAnswer}
        doneLabel={t.answers.once}
        onheld={() => form?.reportValidity() && send(written())}
      />
    {:else}
      <Button look="strong" class="h-11 px-4.5" type="submit" aria-busy={sent}>{submitLabel}</Button>
    {/if}
  </div>
</form>
