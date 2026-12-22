<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { Answer, Approval } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { browserHref } from '../lib/route'
  import { t } from '../lib/texts'
  import ActionButton from '../ui/ActionButton.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  type Props = {
    approval: Approval
    /** Where the browser to take over is. The open conversation, when not said. */
    conversationId?: string
    /** Refusing stands out where there are many requests. */
    refuseLook?: 'quiet' | 'danger'
    /** Something else to do with the request, beside the answers. */
    more?: Snippet
  }
  let { approval, conversationId, refuseLook = 'quiet', more }: Props = $props()

  const app = useApp()
  const handover = $derived(approval.kind === 'handover')

  let sent = $state<Answer | undefined>()
  let failure = $state<string | undefined>()
  /** What stands, as the server told, or else what was just sent. */
  const answer = $derived(approval.answer ?? sent)
  const allowed = $derived(approval.answer === 'once' || approval.answer === 'always')
  const phase = $derived(allowed ? 'done' : sent && sent !== 'refuse' ? 'busy' : 'idle')
  const other = $derived(allowed ? app.otherPerson(approval.by) : undefined)

  function reply(value: Answer) {
    if (answer) return
    sent = value
    failure = undefined
    app.ask({ type: 'answer', approvalId: approval.id, answer: value }).catch((error: unknown) => {
      sent = undefined
      failure = why(error)
    })
  }
</script>

<!-- What only the person does is not authorized: they go and do it, and giving the browser back answers. -->
{#snippet authorize(size: string)}
  {#if handover && !approval.answer}
    <Button look="strong" class={size} onclick={() => (location.hash = browserHref(conversationId ?? app.currentId ?? ''))}>{t.panelNames.browser}</Button>
  {:else}
    <ActionButton label={t.authorize} busyLabel={t.sendingAnswer} doneLabel={other ? t.allowedBy(other) : t.answers.once} {phase} class={size} onclick={() => reply('once')} />
  {/if}
{/snippet}

{#if failure}<Alert>{failure}</Alert>{/if}
{#if approval.answer === 'expired'}
  <p class="text-muted" role="status">{t.answers.expired}</p>
{:else if !app.participates}
  {@render more?.()}
{:else if narrow.current}
  <div class="flex gap-2">
    <Button look={refuseLook === 'danger' ? 'danger' : 'outline'} class="h-12 flex-1" inert={answer !== undefined} onclick={() => reply('refuse')}>
      {t.refuse}
    </Button>
    {@render authorize('h-12 flex-1 [--half:24px]')}
  </div>
  <!-- Reaches further than the other two, so it stands apart from them. -->
  {#if !handover}
    <Button look="quiet" class="h-11" inert={answer !== undefined} onclick={() => reply('always')}>{t.authorizeAlways}</Button>
  {/if}
  {@render more?.()}
{:else}
  <div class="flex items-center gap-2">
    {@render authorize('h-10 px-4.5')}
    {#if !handover}<Button inert={answer !== undefined} onclick={() => reply('always')}>{t.authorizeAlways}</Button>{/if}
    {@render more?.()}
    <span class="flex-1"></span>
    <Button look={refuseLook} inert={answer !== undefined} onclick={() => reply('refuse')}>{t.refuse}</Button>
  </div>
{/if}
