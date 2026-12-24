<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { daysBetween, since, timeOfDay } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Pin } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import InsidePage from './InsidePage.svelte'
  import { pinItem } from './pin'

  /** What was kept at hand in a conversation, each with the way to where it was said. */
  let { conversation }: { conversation: ConversationView } = $props()

  const app = useApp()
  const asked = latest(() => {
    void conversation.pins
    const id = conversation.id
    return () => app.ask({ type: 'pins', conversationId: id })
  })

  function when(at: number): string {
    return daysBetween(at, roughNow()) === 0 ? `${t.today}, ${timeOfDay(at)}` : since(at, roughNow())
  }

  function see(pin: Pin) {
    app.sought = { conversationId: conversation.id, messageId: pin.messageId }
  }
</script>

<InsidePage title={t.inside.pinnedTitle} sub={conversation.title} back={conversationHref(conversation.id)}>
  {#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
  {#if conversation.notice}<Alert>{conversation.notice}</Alert>{/if}
  {#if asked.value}
    <ul class="flex flex-col gap-2">
      {#each asked.value as pin (pin.messageId)}
        {const agent = $derived(pin.agentId === undefined ? undefined : app.agent(pin.agentId))}
        <li class="flex flex-col gap-2 rounded-[22px] surface p-4">
          <div class="flex items-center gap-2">
            {#if agent}<Bot {agent} size={28} />{/if}
            <span class="font-semibold">{agent?.name ?? app.otherPerson(pin.by) ?? t.you}</span>
            <span class="min-w-0 flex-1 text-13 text-muted tabular-nums">{when(pin.at)}</span>
            {#if app.participates}
              <IconButton icon={more.pin} label={t.inside.unpin} look="field" size={36} iconSize={16} onclick={pinItem(app, conversation, pin.messageId).chosen} />
            {/if}
          </div>
          <p class="line-clamp-6 text-15 whitespace-pre-wrap [overflow-wrap:anywhere]">{pin.text}</p>
          <a class="self-start font-medium text-blue-ink" href={conversationHref(conversation.id)} onclick={() => see(pin)}>{t.inside.see}</a>
        </li>
      {:else}
        <li class="py-6 text-center text-muted">{t.inside.noPins}</li>
      {/each}
    </ul>
    {#if app.participates}<p class="px-1 pt-1.5 text-13 text-muted">{t.inside.pinTip}</p>{/if}
  {/if}
</InsidePage>
