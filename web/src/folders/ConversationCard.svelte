<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationSummary } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/texts'
  import BadgeStack from '../ui/BadgeStack.svelte'
  import Tag from '../ui/Tag.svelte'

  type Props = { conversation: ConversationSummary }
  let { conversation }: Props = $props()

  const app = useApp()
</script>

<!-- A conversation in a list of a phone. -->
<a href={conversationHref(conversation.id)} class="flex h-19 items-center gap-3 rounded-[22px] surface px-3.5">
  <BadgeStack agents={app.agentsOf(conversation.agentIds)} size={34} />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate text-15 leading-[21px] font-semibold">{conversation.title}</span>
    <span class="truncate text-13 text-muted">{conversation.latest}</span>
  </span>
  {#if conversation.waiting}
    <Tag tone="orange">{conversation.waiting} <span class="sr-only">{t.waitingForYou}</span></Tag>
  {/if}
</a>
