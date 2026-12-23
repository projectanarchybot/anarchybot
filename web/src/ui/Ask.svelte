<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import GrabHandle from './GrabHandle.svelte'
  import Modal from './Modal.svelte'

  type Props = { title: string; onclose: () => void; children: Snippet; actions: Snippet }
  let { title, onclose, children, actions }: Props = $props()

  const titleId = $props.id()
</script>

<!-- One question in a card: a title, what is being decided and the ways out at the end. -->
<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <div class="flex min-h-0 flex-col gap-4 p-6 max-mid:px-5">
    <h2 class="text-20 font-semibold" id={titleId}>{title}</h2>
    <div class="flex min-h-0 flex-col gap-3.5 overflow-y-auto">{@render children()}</div>
    <div class="flex flex-none flex-wrap items-center justify-end gap-2 pt-1">{@render actions()}</div>
  </div>
</Modal>
