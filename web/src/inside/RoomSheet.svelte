<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { Room } from '../lib/protocol'
  import { newConversationHref } from '../lib/route'
  import Button from '../ui/Button.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import Modal from '../ui/Modal.svelte'
  import Ring from './Ring.svelte'
  import { percentOf } from './room'

  type Props = { conversation: ConversationView; room: Room; onclose: () => void }
  let { conversation, room, onclose }: Props = $props()

  const app = useApp()
  const titleId = $props.id()
  const percent = $derived(percentOf(room.used, room.window))
  const parts = $derived([
    { name: t.inside.messages, color: 'bg-blue', tokens: room.used - room.memory - room.files },
    { name: t.inside.remembered, color: 'bg-violet', tokens: room.memory },
    { name: t.inside.attachments, color: 'bg-green', tokens: room.files },
  ])
  let asked = $state(false)

  function summarize() {
    asked = true
    app.ask({ type: 'summarizeNow', conversationId: conversation.id }).catch(() => (asked = false))
  }

  function startOver() {
    onclose()
    location.hash = newConversationHref(room.agentId)
  }
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <div class="flex min-h-0 flex-col overflow-y-auto p-5">
    <div class="flex items-center gap-4 px-2.5 pb-2.5">
      <Ring {percent} size={64} />
      <div>
        <h2 class="text-22 font-semibold tabular-nums" id={titleId}>{t.inside.used(percent)}</h2>
        <p class="text-muted">{t.inside.stillReads(app.agent(room.agentId).name)}</p>
      </div>
    </div>
    <ul class="px-2.5">
      {#each parts as part (part.name)}
        <li class="flex h-11 items-center gap-3 text-15">
          <span class={['size-2.5 flex-none rounded-full', part.color]} aria-hidden="true"></span>
          <span class="flex-1">{part.name}</span>
          <span class="text-muted tabular-nums">{percentOf(part.tokens, room.window)}%</span>
        </li>
      {/each}
    </ul>
    <p class="px-2.5 py-2 text-13 text-muted">{t.inside.estimate}</p>
    {#if room.summarizes}
      <Button class="h-12 w-full text-15" onclick={summarize} inert={asked}>{t.inside.summarize}</Button>
    {/if}
    <!-- There from the start, so that screen readers hear it. -->
    <p class="px-2.5 text-center text-13 text-muted empty:hidden" role="status">{asked ? t.inside.willSummarize : ''}</p>
    <Button look="quiet" class="h-12 w-full text-15" onclick={startOver}>{t.inside.startOver}</Button>
  </div>
</Modal>
