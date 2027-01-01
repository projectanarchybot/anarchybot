<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { FileEntry } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import MessageField from '../ui/MessageField.svelte'
  import { sortOf } from './describe'

  type Props = { file: FileEntry; conversationId: string; cells: string }
  let { file, conversationId, cells }: Props = $props()

  const app = useApp()
  let wish = $state('')
  let sent = $state(false)
  const label = $derived({ sheet: t.shelf.ask, slides: t.shelf.askSlides }[sortOf(file) as string] ?? t.shelf.askText)

  function send() {
    const text = wish.trim()
    if (!text) return
    app.say(conversationId, t.shelf.asked(file.name, cells, text))
    wish = ''
    sent = true
  }
</script>

<!-- A message to the bot of the file, which goes to its conversation. -->
<div class="flex-none px-4 pb-4 max-mid:px-3 max-mid:pb-3">
  {#if sent}
    <p class="px-3 pb-2 text-13 text-muted" role="status">{t.shelf.sent} <a class="font-medium text-blue-ink" href={conversationHref(conversationId)}>{t.shelf.seeConversation}</a></p>
  {/if}
  <div class="flex min-h-15 items-center gap-2.5 rounded-[30px] border border-outline bg-card pr-2 pl-2.5">
    {#if file.agentId}<Bot agent={app.agent(file.agentId)} size={36} state="listening" />{/if}
    <MessageField class="max-h-40 min-w-0 flex-1 bg-transparent py-2 text-15 max-mid:text-16" rows={1} aria-label={label} placeholder={label} bind:value={wish} onsend={send} />
    <IconButton icon="arrowUp" label={t.shelf.send} size={44} look="strong" disabled={wish.trim() === ''} onclick={send} />
  </div>
</div>
