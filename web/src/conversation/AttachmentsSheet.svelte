<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import Icon from '../ui/Icon.svelte'
  import Modal from '../ui/Modal.svelte'
  import AttachmentList from './AttachmentList.svelte'
  import Uploads from './Uploads.svelte'

  type Props = {
    conversation: ConversationView
    /** Absent when files cannot be attached. */
    onadd?: () => void
    onremove: (id: string) => void
    onclose: () => void
  }
  let { conversation, onadd, onremove, onclose }: Props = $props()

  const app = useApp()
  const titleId = $props.id()
</script>

<!-- The attachments where there is no column for them. -->
<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <header class="flex flex-none items-center gap-3 px-5 pt-5 pb-4">
    <h2 class="min-w-0 flex-1 text-20 font-semibold" id={titleId}>{t.attachments}</h2>
    {#if app.participates}
      <Button class="flex h-11 items-center gap-2 px-4.5" disabled={!onadd} onclick={onadd}>
        <Icon name="plus" size={16} />
        {t.conversationMenu.addAttachment}
      </Button>
    {/if}
  </header>
  <div class="flex min-h-0 flex-col gap-3 overflow-y-auto px-5 pb-6">
    <Uploads {conversation} />
    <AttachmentList attachments={conversation.attachments} {onremove} roomy />
  </div>
</Modal>
