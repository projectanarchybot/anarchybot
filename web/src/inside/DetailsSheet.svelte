<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'

  /** The details where there is no room beside the conversation. */
  let { onclose, children }: { onclose: () => void; children: Snippet } = $props()

  const titleId = $props.id()
</script>

<Modal labelledby={titleId} width={420} placement="tall" {onclose}>
  {#if narrow.current}
    <DialogHeader title={t.inside.details} id={titleId} {onclose} />
  {:else}
    <!-- The column has its own way to close, with the face. -->
    <h2 class="sr-only" id={titleId}>{t.inside.details}</h2>
  {/if}
  {@render children()}
</Modal>
