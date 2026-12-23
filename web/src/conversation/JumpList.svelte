<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { daysBetween, timeOfDay } from '../lib/format'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Topic } from '../lib/protocol'
  import Icon from '../ui/Icon.svelte'
  import { hangUnder } from '../ui/hang'
  import { more } from '../ui/moreIcons'
  import Popover from '../ui/Popover.svelte'

  type Props = { conversation: ConversationView; opener: HTMLElement; onclose: () => void }
  let { conversation, opener, onclose }: Props = $props()

  const app = useApp()
  const id = $props.id()
  let list = $state<HTMLElement>()
  let topics = $state.raw<Topic[]>()

  const when = (at: number) => (daysBetween(at, Date.now()) === 0 ? t.long.today(timeOfDay(at)) : longDay(at))

  onMount(async () => {
    // A refusal is already logged by the connection, and there is nothing to jump to.
    topics = await app.ask({ type: 'topics', conversationId: conversation.id }).catch(() => [])
    await tick()
    if (!list) return
    hangUnder(list, opener)
    list.showPopover()
    list.querySelector('button')?.focus()
  })

  function go(messageId: string) {
    // Closed first, so that giving the focus back does not take it from the message.
    list?.hidePopover()
    app.sought = { conversationId: conversation.id, messageId }
  }
</script>

<Popover {id} style="--width: 340px" sheet bind:element={list} aria-label={t.conversationMenu.jump} ontoggle={(event) => event.newState === 'closed' && onclose()}>
  <ul class="flex flex-col gap-3.5 p-3">
    {#each topics as topic (topic.messageId)}
      <li>
        <button type="button" class="flex min-h-13 w-full items-center gap-3 rounded-[18px] bg-field px-3.5 text-left" onclick={() => go(topic.messageId)}>
          <Icon name={more.hash} class="text-muted" />
          <span class="min-w-0 flex-1">
            <span class="block truncate font-semibold">{topic.text}</span>
            <span class="block text-13 text-muted">{when(topic.at)}</span>
          </span>
        </button>
      </li>
    {:else}
      <li class="text-center text-13 text-muted">{t.long.nowhere}</li>
    {/each}
  </ul>
</Popover>
