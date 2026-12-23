<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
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
  const done = $derived(parts.filter((part) => part.done).length)
  // Open while something is missing, and closed when the conversation is opened again with all done.
  const opened = missing()
  function missing() {
    return parts.length === 0 || done < parts.length
  }
</script>

{#if parts.length > 0}
  <details class="group rounded-[22px] border border-line p-3.5 max-mid:bg-panel" open={opened}>
    <summary class="flex h-8 cursor-pointer list-none items-center gap-2.5 [&::-webkit-details-marker]:hidden">
      <Icon name="listChecks" size={20} />
      <span class="flex-1 text-15 font-semibold">{t.inside.tasks}</span>
      <span class={['text-13 font-medium tabular-nums', done === parts.length ? 'text-green-ink' : 'text-muted']}>{t.inside.done(done, parts.length)}</span>
      <Icon name="chevronDown" size={16} class="-rotate-90 text-muted transition-transform duration-200 group-open:rotate-0" />
    </summary>
    <ul class="flex flex-col gap-0.5 pt-0.5">
      {#each parts as part (part.key)}
        <li class="flex min-h-9 items-center gap-2.5">
          <span
            class={['flex size-5.5 flex-none items-center justify-center rounded-full', part.done ? 'bg-green text-white' : 'border-2 border-green']}
            role="img"
            aria-label={t.stepStatus[part.done ? 'done' : 'running']}
          >
            {#if part.done}<Icon name="check" size={13} />{:else}<span class="size-2 rounded-full bg-green"></span>{/if}
          </span>
          <span class={['min-w-0 flex-1 truncate', part.done ? 'text-muted' : 'font-semibold']} title={part.task}>{part.task}</span>
          <span class="sr-only">{part.agent.name}</span>
          <Bot agent={part.agent} size={24} state={part.done ? 'done' : 'working'} />
        </li>
      {/each}
    </ul>
  </details>
{/if}
