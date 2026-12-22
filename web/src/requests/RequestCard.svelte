<script lang="ts">
  import AnswerButtons from '../conversation/AnswerButtons.svelte'
  import { asking, sends } from '../conversation/describe'
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { minutesUntil } from '../lib/format'
  import type { Request } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  /** `first` is the one that has waited the longest, drawn to be answered before the others. */
  type Props = { request: Request; first: boolean }
  let { request, first }: Props = $props()

  /** From how close to the end the time left is said. */
  const SOON = 15

  const app = useApp()
  const id = $props.id()
  const agent = $derived(app.agent(request.agentId))
  const approval = $derived(request.approval)
  const out = $derived(sends(approval))
  const step = $derived(approval.kind === 'step')
  const minutes = $derived(minutesUntil(approval.expiresAt, now()))
  const left = $derived(minutes < SOON ? t.requests.expiresIn(minutes) : undefined)
  const under = $derived.by(() => {
    if (out) return approval.command ? agent.name : approval.target
    if (!narrow.current) return t.requests.by(agent.name, request.title)
    return left ? `${agent.name}, ${left.toLowerCase()}` : agent.name
  })
  // What will be done is read before saying yes: a phone leaves out only the reason.
  const what = $derived(out ? approval.command : (approval.command ?? approval.target))
  const why = $derived(narrow.current ? undefined : approval.reason)

  async function openConversation(toWrite = false) {
    // A conversation is shown under its own project.
    await app.changeProject(request.projectId)
    app.wantsToWrite = toWrite
    location.hash = conversationHref(request.conversationId)
  }
</script>

{#snippet other()}
  {#if narrow.current}
    <Button class="h-12 flex-1" onclick={() => void openConversation()}>{t.requests.read}</Button>
  {:else}
    <Button class="h-11 flex-1" onclick={() => void openConversation(true)}>{t.requests.change}</Button>
  {/if}
{/snippet}

<article class={['card', first && 'first']} aria-labelledby={id}>
  <div class="flex items-center gap-3">
    <Bot {agent} size={44} state="waiting" />
    <div class="min-w-0 flex-1">
      <h2 class="text-16 font-semibold" {id}>{asking(approval)}</h2>
      <p class="truncate text-13 text-muted">{under}</p>
      {#if left && (out || !narrow.current)}<p class="text-13 text-orange-ink">{left}</p>{/if}
    </div>
  </div>

  {#if why || what}
    <div class="flex max-h-60 flex-col gap-2 overflow-y-auto rounded-[14px] bg-field px-4 py-3">
      {#if why}<p class="text-15 [overflow-wrap:anywhere]">{why}</p>{/if}
      {#if what}<code class="font-mono text-13 [overflow-wrap:anywhere] whitespace-pre-wrap">{what}</code>{/if}
    </div>
  {/if}

  <AnswerButtons
    {approval}
    conversationId={request.conversationId}
    home={{
      allow: out ? t.send : step ? t.goOn : t.authorize,
      refuse: out ? t.requests.dontSend : step ? t.stopHere : t.requests.dontAuthorize,
      other,
    }}
  />
</article>

<style>
  .card {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 14px;
    padding: 18px;
    border: 1px solid var(--line);
    border-radius: 24px;
    background: var(--panel);
  }

  .first {
    border: 1.5px solid var(--orange);
    box-shadow: 0 10px 28px #f060101f;
  }

  @media (width < 820px) {
    .card {
      gap: 12px;
      padding: 16px;
      border-radius: 22px;
    }
  }
</style>
