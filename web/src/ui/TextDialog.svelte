<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import type { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Dialog from './Dialog.svelte'

  type Props = {
    title: string
    /** What the text is, for screen readers. */
    label: string
    text: string
    submitLabel?: string
    /** Read before the text. */
    about?: string
    /** Saving it empty says there is nothing. */
    mayEmpty?: boolean
    /** What else there is to fill in, after the text. */
    children?: Snippet
    /** As of `Dialog`: the window stays until who opened it closes it. */
    sending?: Asking
    onclose: () => void
    onsave: (text: string) => void
  }
  let { title, label, text, submitLabel = t.form.save, about, mayEmpty = false, children, sending, onclose, onsave }: Props = $props()

  let draft = $state(untrack(() => text))
</script>

<!-- A text written before, to be changed. -->
<Dialog {title} {submitLabel} {sending} {onclose} onsubmit={() => (mayEmpty || draft.trim() !== '') && onsave(draft.trim())}>
  <div class="flex flex-col gap-3">
    {#if about}<p class="text-muted">{about}</p>{/if}
    <textarea class="control min-h-32 resize-y py-3.5 max-mid:text-16" aria-label={label} data-autofocus bind:value={draft}></textarea>
    {@render children?.()}
  </div>
</Dialog>
