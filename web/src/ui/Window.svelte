<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import GrabHandle from './GrabHandle.svelte'
  import Modal from './Modal.svelte'

  type Props = {
    title: string
    onclose: () => void
    /** What the button that sends does, and Enter in a field. */
    onsubmit?: () => void
    children: Snippet
    /** The buttons, the way out first. */
    actions: Snippet
  }
  let { title, onclose, onsubmit, children, actions }: Props = $props()

  const titleId = $props.id()
</script>

<!-- A small window over the page: a title, something to read or answer, and its buttons. -->
<Modal labelledby={titleId} width={420} {onclose}>
  <form
    class="flex min-h-0 flex-col gap-4 p-6 max-mid:pt-3.5"
    onsubmit={(event) => {
      event.preventDefault()
      onsubmit?.()
    }}
  >
    {#if narrow.current}<GrabHandle />{/if}
    <h2 class="text-20 leading-[27px] font-semibold" id={titleId}>{title}</h2>
    <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto">{@render children()}</div>
    <div class="flex flex-none justify-end gap-2 pt-1">{@render actions()}</div>
  </form>
</Modal>
