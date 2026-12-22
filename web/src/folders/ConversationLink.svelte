<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationSummary } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/texts'
  import { carry } from './drag'

  type Props = { conversation: ConversationSummary; class?: string }
  let { conversation, class: extra = '' }: Props = $props()

  const app = useApp()
  const current = $derived(conversation.id === app.currentId)
</script>

<a
  href={conversationHref(conversation.id)}
  class={[
    'flex h-10.5 items-center gap-2.5 rounded-[14px] px-3',
    current ? 'bg-card font-medium shadow-[0_1px_3px_#0000001a]' : 'text-muted hover:text-ink',
    extra,
  ]}
  aria-current={current ? 'page' : undefined}
  draggable={app.participates}
  ondragstart={(event) => carry(event, conversation.id)}
>
  <span class="min-w-0 flex-1 truncate">{conversation.title}</span>
  {#if conversation.waiting}
    <span class="size-2 flex-none rounded-full bg-orange"><span class="sr-only">{t.waitingForYou}</span></span>
  {:else if app.simple && app.working(conversation.id)}
    <span class="size-2 flex-none rounded-full bg-green"><span class="sr-only">{t.atWork}</span></span>
  {/if}
</a>
