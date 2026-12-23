<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Approval } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'

  type Props = { approval: Approval; browser: string; onclose: () => void }
  let { approval, browser, onclose }: Props = $props()

  const titleId = $props.id()
  let missing = $state(false)
</script>

<!-- The page as it was when the person was asked. -->
<Modal labelledby={titleId} width={760} {onclose}>
  <DialogHeader title={t.confirm.page} id={titleId} {onclose} />
  <div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-6 pb-6 max-mid:px-5">
    {#if missing}
      <p class="text-muted">{t.confirm.noPicture}</p>
    {:else}
      <img class="w-full rounded-2xl border border-line" src="/approvals/{approval.id}/picture" alt={t.confirm.page} onerror={() => (missing = true)} />
    {/if}
    <Button class="h-11 self-start px-4.5" onclick={() => (location.hash = browser)}>{t.confirm.open}</Button>
  </div>
</Modal>
