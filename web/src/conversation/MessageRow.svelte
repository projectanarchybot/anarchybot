<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { MessageView } from '../lib/conversation.svelte'
  import { timeOfDay } from '../lib/format'
  import type { Answer } from '../lib/protocol'
  import { t } from '../lib/texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import ApprovalCard from './ApprovalCard.svelte'
  import Steps from './Steps.svelte'

  type Props = { message: MessageView; onanswer: (answer: Answer) => void }
  let { message, onanswer }: Props = $props()

  const ENGINES = { claude: 'Claude', codex: 'Codex' }

  const app = useApp()
  const agent = $derived(message.agentId === undefined ? undefined : app.agent(message.agentId))
  const at = $derived(timeOfDay(message.at))

  let row = $state<HTMLElement>()

  function forgetApproval() {
    // The button that had the focus is going away with the card.
    const hadFocus = row?.contains(document.activeElement)
    message.approval = undefined
    message.answer = undefined
    if (hadFocus) row?.focus({ preventScroll: true })
  }
</script>

{#if agent}
  <article class="grid grid-cols-[auto_1fr] gap-x-2 mid:gap-x-3.5" id="message-{message.id}" tabindex="-1" bind:this={row}>
    <div class="flex items-start mid:row-span-2"><AgentBadge {agent} size={narrow.current ? 30 : 36} /></div>
    <header class="flex min-h-[30px] items-center gap-2 mid:min-h-6">
      <h2 class="font-semibold">{agent.name}</h2>
      <span class="text-13 text-muted max-mid:hidden">{ENGINES[agent.engine]}</span>
      <time class="text-13 text-muted tabular-nums">{at}</time>
    </header>
    <div class="flex min-w-0 flex-col gap-2.5 pt-2.5 max-mid:col-span-2">
      {#if message.blocks.length > 0 || message.open}<Markdown blocks={message.blocks} caret={message.open} />{/if}
      {#if message.steps.length > 0}<Steps steps={message.steps} />{/if}
      {#if message.approval}
        <ApprovalCard approval={message.approval} answered={message.answer} {onanswer} onleave={forgetApproval} />
      {/if}
    </div>
  </article>
{:else}
  <article class="flex justify-end" id="message-{message.id}">
    <h2 class="sr-only">{t.you}, {at}</h2>
    <p
      class="max-w-[500px] rounded-[22px] rounded-br-lg bg-field px-4.5 py-[13px] text-15 [overflow-wrap:anywhere] whitespace-pre-wrap max-mid:max-w-[84%] max-mid:border max-mid:border-line max-mid:bg-panel max-mid:px-4 max-mid:py-3"
    >{message.plainText}</p>
  </article>
{/if}

<style>
  article:focus {
    outline: none;
  }
</style>
