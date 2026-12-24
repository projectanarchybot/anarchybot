<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Count from '../ui/Count.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import { requestCard } from './request'

  type Props = {
    conversation: ConversationView
    onend: () => void
    /** Takes the person to the request that is waiting. */
    onsee: (messageId: string) => void
  }
  let { conversation, onend, onsee }: Props = $props()

  /** A card showing less than this at the bottom has not really been seen. */
  const PEEK = 120

  const app = useApp()
  const waiting = $derived(conversation.activities.find((activity) => activity.state === 'waiting'))
  const writer = $derived(conversation.messages.findLast((message) => message.open)?.agentId)

  let requestIsBelow = $state(false)

  /** The last message there was when the end was left: what is after it came meanwhile. */
  const left = $derived.by(() => {
    const shown = conversation
    return untrack(() => shown.messages.at(-1)?.id)
  })
  const came = $derived.by(() => {
    const at = conversation.messages.findLastIndex((message) => message.id === left)
    return at < 0 ? 0 : conversation.messages.length - 1 - at
  })

  $effect(() => {
    requestIsBelow = false
    const card = waiting && requestCard(waiting.messageId)
    if (!card) return
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry) requestIsBelow = !entry.isIntersecting && entry.boundingClientRect.top > (entry.rootBounds?.top ?? 0)
      },
      { root: card.closest('[data-scroller]'), rootMargin: `0px 0px -${PEEK}px` },
    )
    observer.observe(card)
    return () => observer.disconnect()
  })

  /** Someone waiting for an answer comes before any other news. */
  const request = $derived(requestIsBelow ? waiting : undefined)
  const news = $derived(
    request ? t.pill.waiting(app.agent(request.agentId).name) : writer ? t.writing(app.agent(writer).name) : undefined,
  )
</script>

<button
  type="button"
  class={[
    'absolute right-3 bottom-1.5 flex h-11 items-center justify-center gap-2 rounded-full font-medium shadow-[0_8px_24px_#0000002e] mid:right-1/2 mid:bottom-4 mid:translate-x-1/2',
    news ? 'bg-strong px-4.5 text-on-strong' : 'w-11 border border-line bg-card',
  ]}
  title={t.toEnd}
  onclick={() => (request ? onsee(request.messageId) : onend())}
>
  {news}
  {#if !request}<span class="sr-only">{t.toEnd}</span>{/if}
  <Icon name={more.arrowDown} />
  {#if came > 0}
    <span class="sr-only">{t.cameMeanwhile(came)}</span>
    <span class="absolute -top-1.5 -right-1.5" aria-hidden="true"><Count value={came} solid /></span>
  {/if}
</button>
