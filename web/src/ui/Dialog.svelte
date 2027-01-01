<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import type { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from './Alert.svelte'
  import Button from './Button.svelte'
  import DialogHeader from './DialogHeader.svelte'
  import Modal from './Modal.svelte'

  type Props = {
    title: string
    /** Without one there is nothing to submit yet, only to leave. */
    submitLabel?: string
    /** The word of the way out, when it is not to cancel. */
    cancelLabel?: string
    /** While the answer to the last submit is on its way. */
    busy?: boolean
    /** While busy, the submit button also looks it. */
    dimmed?: boolean
    /**
     * What the window sends: it says that it is on its way and offers it again when it failed.
     * Who opened the window closes it on a yes, so that nothing typed is lost on a no.
     */
    sending?: Asking
    /** What is submitted takes something away for good. */
    danger?: boolean
    onback?: () => void
    onclose: () => void
    onsubmit: () => void
    /** Something else that can be done with what was filled in, away from the two ways out. */
    aside?: Snippet
    /** A step on the way to the submit, or another way out, beside it. */
    middle?: Snippet
    /** In place of the two ways out, where the window only shows. */
    actions?: Snippet
    /** Narrower than usual, for a form of a few short lines. */
    width?: number
    children: Snippet
  }
  let { title, submitLabel, cancelLabel = t.cancel, busy = false, dimmed = false, sending, danger = false, onback, onclose, onsubmit, aside, middle, actions, width, children }: Props = $props()

  const titleId = $props.id()
  const waiting = $derived(busy || !!sending?.busy)
  const off = $derived(!!sending?.busy || (dimmed && busy))
  const said = $derived(sending?.busy ? t.form.sending : sending?.failure ? t.form.tryAgain : submitLabel)
</script>

<!-- A form over the page: a title, what is asked, and the two ways out. -->
<Modal labelledby={titleId} {onclose} {width}>
  <form
    class="flex min-h-0 flex-col"
    onsubmit={(event) => {
      event.preventDefault()
      if (!waiting) onsubmit()
    }}
  >
    <DialogHeader {title} id={titleId} {onclose} {onback} />
    <div class="min-h-0 overflow-y-auto px-6 pb-4.5 max-mid:px-5">
      {@render children()}
      {#if sending?.failure}<div class="pt-3"><Alert>{sending.failure}</Alert></div>{/if}
    </div>
    {#if actions || submitLabel !== undefined || !narrow.current}
      <footer class="flex flex-none items-center justify-end gap-2 px-6 py-4.5 max-mid:px-5 max-mid:pt-0 max-mid:pb-5 mid:border-t mid:border-line">
        {#if aside}<div class="mr-auto">{@render aside()}</div>{/if}
        {#if actions}
          {@render actions()}
        {:else if !narrow.current}
          <Button look="quiet" onclick={onclose}>{cancelLabel}</Button>
        {/if}
        {@render middle?.()}
        {#if submitLabel !== undefined}
          <Button look={danger ? 'danger' : 'strong'} class={['h-10 px-4.5 max-mid:h-13 max-mid:flex-1 max-mid:text-16', off && 'opacity-60']} type="submit" aria-busy={waiting} aria-disabled={off}>
            {said}
          </Button>
        {/if}
      </footer>
    {/if}
  </form>
</Modal>
