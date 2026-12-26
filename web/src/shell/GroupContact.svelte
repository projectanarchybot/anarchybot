<script lang="ts">
  import { carry } from '../folders/drag'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationSummary } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/texts'
  import Dots from '../ui/Dots.svelte'
  import ContactRow from './ContactRow.svelte'

  type Props = { conversation: ConversationSummary; pinned: boolean }
  let { conversation, pinned }: Props = $props()

  const app = useApp()
  const current = $derived(conversation.id === app.currentId)
  /** Something new since it was last on screen, or marked by the person to be read later. */
  const news = $derived((app.order.unread?.includes(conversation.id) ?? false) || (!current && app.hasNews(conversation)))
  const answering = $derived(
    app.workspace?.live.some((one) => one.conversationId === conversation.id && one.activity.state === 'working') ?? false,
  )
</script>

<ContactRow
  channel
  href={conversationHref(conversation.id)}
  {current}
  name={conversation.title}
  strong={current || news || Boolean(conversation.waiting)}
  hint={conversation.latest}
  {pinned}
  draggable={app.participates}
  ondragstart={(event) => app.participates && carry(event, conversation.id)}
>
  {#snippet lead()}
    {const picture = $derived(app.groupPhotoAddress(conversation.id, conversation.photo))}
    {#if picture}
      <img class="size-4.75 flex-none rounded-full object-cover" src={picture} alt="" />
    {:else}
      <span class={['flex w-4.75 flex-none justify-center text-18 leading-5 font-medium', !current && 'text-muted']} aria-hidden="true">#</span>
    {/if}
  {/snippet}
  <span class="sr-only">{#if answering}{t.botState.working}.{/if} {conversation.latest}</span>
  {#if answering}<span class="flex-none" data-when><Dots size={4} class="py-1 text-green-ink" /></span>{/if}
  {#if news || conversation.waiting}
    <span class="size-2 flex-none rounded-full bg-orange">
      {#if news}<span class="sr-only">{t.unread}</span>{/if}
      {#if conversation.waiting}<span class="sr-only">{t.waitingForYou}</span>{/if}
    </span>
  {/if}
</ContactRow>
