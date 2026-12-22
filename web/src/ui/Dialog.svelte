<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/texts'
  import Button from './Button.svelte'
  import IconButton from './IconButton.svelte'
  import Modal from './Modal.svelte'

  type Props = {
    title: string
    submitLabel: string
    /** While the answer to the last submit is on its way. */
    busy?: boolean
    onclose: () => void
    onsubmit: () => void
    children: Snippet
  }
  let { title, submitLabel, busy = false, onclose, onsubmit, children }: Props = $props()

  const titleId = $props.id()
</script>

<!-- A form over the page: a title, what is asked, and the two ways out. -->
<Modal labelledby={titleId} {onclose}>
  <form
    class="flex min-h-0 flex-col"
    onsubmit={(event) => {
      event.preventDefault()
      if (!busy) onsubmit()
    }}
  >
    {#if narrow.current}<span class="mx-auto mt-3 h-[5px] w-10 flex-none rounded-full bg-outline" aria-hidden="true"></span>{/if}
    <header class="flex flex-none items-center gap-3 px-6 pt-5.5 pb-4 max-mid:px-5 max-mid:pt-3.5 max-mid:pb-3.5">
      <h2 class="min-w-0 flex-1 text-20 font-semibold max-mid:text-22" id={titleId}>{title}</h2>
      <IconButton icon="x" label={t.close} look="outline" size={narrow.current ? 44 : 40} onclick={onclose} />
    </header>
    <div class="min-h-0 overflow-y-auto px-6 pb-4.5 max-mid:px-5">{@render children()}</div>
    <footer class="flex flex-none items-center justify-end gap-2 px-6 py-4.5 max-mid:px-5 max-mid:pt-0 max-mid:pb-5 mid:border-t mid:border-line">
      {#if !narrow.current}<Button look="quiet" onclick={onclose}>{t.cancel}</Button>{/if}
      <Button look="strong" class="h-10 px-4.5 max-mid:h-13 max-mid:flex-1 max-mid:text-16" type="submit" aria-busy={busy}>
        {submitLabel}
      </Button>
    </footer>
  </form>
</Modal>
