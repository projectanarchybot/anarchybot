<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { t } from '../lib/texts'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'

  /** The work a bot shared out in one of its messages: each part, how it stands and who has it. */
  type Props = { conversation: ConversationView; message: MessageView }
  let { conversation, message }: Props = $props()

  const app = useApp()
  /** The answers teammates gave to it, before the person or the bot itself spoke again. */
  const parts = $derived.by(() => {
    const later = conversation.messages.slice(conversation.messages.indexOf(message) + 1)
    const end = later.findIndex((one) => one.agentId === undefined || one.agentId === message.agentId)
    return later
      .slice(0, end < 0 ? later.length : end)
      .flatMap((one) =>
        one.asked && one.asked.agentId === message.agentId && one.agentId !== undefined
          ? [{ key: one.id, task: one.asked.task, agent: app.agent(one.agentId), done: !one.open }]
          : [],
      )
  })
</script>

{#if parts.length > 0}
  <ul class="rounded-[18px] border border-line px-3.5 py-2 max-mid:bg-panel">
    {#each parts as part (part.key)}
      <li class="flex min-h-8.5 items-center gap-2.5">
        <span
          class={['flex size-5.5 flex-none items-center justify-center rounded-full', part.done ? 'bg-green text-white' : 'border-2 border-green']}
          role="img"
          aria-label={t.stepStatus[part.done ? 'done' : 'running']}
        >
          {#if part.done}<Icon name="check" size={13} />{:else}<span class="size-2 rounded-full bg-green"></span>{/if}
        </span>
        <span class={['min-w-0 flex-1 truncate', !part.done && 'font-semibold']} title={part.task}>{part.task}</span>
        <span class="sr-only">{part.agent.name}</span>
        <Bot agent={part.agent} size={24} state={part.done ? 'done' : 'working'} />
      </li>
    {/each}
  </ul>
{/if}
