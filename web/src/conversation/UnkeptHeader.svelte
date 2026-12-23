<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import { CHATS } from '../lib/route'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'

  let { conversation }: { conversation: ConversationView } = $props()

  const app = useApp()
  const agents = $derived(app.agentsOf(conversation.agentIds))
</script>

<header class="flex h-[72px] flex-none items-center gap-2.5 px-6 max-mid:h-15 max-mid:gap-2 max-mid:px-3 mid:border-b mid:border-line">
  {#if narrow.current}
    <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={CHATS} />
  {/if}
  {#if agents[0]}<Bot agent={agents[0]} size={32} />{/if}
  <div class="min-w-0 flex-1">
    <h1 class="truncate text-16 font-semibold mid:text-18">{t.about.noMemory}</h1>
    <p class="truncate text-13 text-muted">{list(agents.map((agent) => agent.name))}</p>
  </div>
  <Button class="h-11 px-4" onclick={() => app.endUnkept(conversation)}>{t.about.end}</Button>
</header>
