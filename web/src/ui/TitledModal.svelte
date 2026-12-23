<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import GrabHandle from './GrabHandle.svelte'
  import Modal from './Modal.svelte'

  type Props = { title: string; onclose: () => void; children: Snippet }
  let { title, onclose, children }: Props = $props()

  const titleId = $props.id()
</script>

<!-- A narrow card over the page that begins with its title. -->
<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <div class="flex min-h-0 flex-col gap-4 p-6 max-mid:px-5">
    <h2 class="text-20 font-semibold" id={titleId}>{title}</h2>
    {@render children()}
  </div>
</Modal>
