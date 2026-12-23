<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { LinkCard } from '../lib/protocol'
  import Icon from '../ui/Icon.svelte'

  type Props = { conversation: ConversationView; messageId: string; url: string }
  let { conversation, messageId, url }: Props = $props()

  const app = useApp()
  let card = $state.raw<LinkCard>()

  // Asked for once per address; nothing is shown when the page says nothing of itself.
  $effect(() => {
    const question = { type: 'linkCard' as const, conversationId: conversation.id, messageId, url }
    void app.ask(question).then(
      (found) => (card = found ?? undefined),
      () => {},
    )
  })
</script>

{#if card}
  <a class="flex items-center gap-3.5 rounded-[18px] border border-line p-2.5 hover:bg-field" href={url} target="_blank" rel="noopener noreferrer">
    <span class="flex size-19 flex-none items-center justify-center rounded-xl bg-blue-soft text-blue-ink"><Icon name="image" size={22} /></span>
    <span class="min-w-0 flex-1">
      <span class="block truncate font-semibold">{card.title}</span>
      {#if card.description}<span class="line-clamp-2 text-13 text-muted">{card.description}</span>{/if}
      <span class="block truncate text-12 text-muted">{new URL(url).host}</span>
    </span>
  </a>
{/if}
