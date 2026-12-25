<script module lang="ts">
  /** A message this person wrote themselves, not one written in their place. */
  export const wrote = (app: App, message: MessageView) =>
    !message.agentId && !message.routine && !message.app && !message.automation && (message.by ?? 'owner') === app.person

  /** Who wrote it, and whoever the conversation is of. */
  export const mayErase = (app: App, conversation: ConversationView, message: MessageView | undefined) =>
    app.participates && (!!conversation.owned || (!!message && wrote(app, message)))
</script>

<script lang="ts">
  import { useApp, type App } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Attachment } from '../lib/protocol'
  import Ask from '../ui/Ask.svelte'

  /** Asks before a message, or one file of it, is taken away with what was answered. */
  type Props = { conversation: ConversationView; messageId: string; file?: Attachment; onclose: () => void }
  let { conversation, messageId, file, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** What was answered to it, as far as it is on screen. */
  const answers = $derived.by(() => {
    const from = conversation.messages.findIndex((one) => one.id === messageId)
    if (from < 0) return []
    const after = conversation.messages.slice(from + 1)
    const next = after.findIndex((one) => one.agentId === undefined)
    return next < 0 ? after : after.slice(0, next)
  })
  const bots = $derived([...new Set(answers.flatMap((one) => (one.agentId === undefined ? [] : [app.agent(one.agentId).name])))])
  const along = $derived.by(() => {
    if (file) return
    const sent = conversation.attachments.filter((one) => one.messageId === messageId && !one.saidIn && !one.made)
    if (sent.length === 0) return
    if (sent.length > 1) return 'files' as const
    return sent[0]!.kind === 'image' ? ('photo' as const) : ('file' as const)
  })

  async function erase() {
    const gone = await asking.run(() => app.ask({ type: 'erase', conversationId: conversation.id, messageId, attachmentId: file?.id }))
    if (gone) onclose()
  }
</script>

<Ask title={file ? t.said.eraseFile(file.kind === 'image') : t.said.eraseMessage} {onclose} accept={{ label: t.said.erase, asking, run: erase }}>
  <p class="text-muted">{t.said.erasing(answers.length > 0, along, list(bots), bots.length > 1)}</p>
</Ask>
