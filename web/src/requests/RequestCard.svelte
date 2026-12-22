<script lang="ts">
  import AnswerButtons from '../conversation/AnswerButtons.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { minutesUntil } from '../lib/format'
  import type { Request } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Tag from '../ui/Tag.svelte'

  /** `first` is the one that has waited the longest, drawn to be answered before the others. */
  type Props = { request: Request; first: boolean; stacked?: boolean }
  let { request, first, stacked = false }: Props = $props()
  /** A narrow column draws the card as a phone does. */
  const tight = $derived(narrow.current || stacked)

  const app = useApp()
  const id = $props.id()
  const agent = $derived(app.agent(request.agentId))
  const approval = $derived(request.approval)
  const left = $derived(t.requests.expiresIn(minutesUntil(approval.expiresAt, now())))

  async function openConversation() {
    // A conversation is shown under its own project.
    await app.changeProject(request.projectId)
    location.hash = conversationHref(request.conversationId)
  }
</script>

{#snippet open()}
  <Button look="quiet" class="h-10 px-4.5 max-mid:h-11" onclick={() => void openConversation()}>{t.requests.open}</Button>
{/snippet}

<article class={['card', first && 'first']} aria-labelledby={id}>
  <div class="flex items-center gap-3.5">
    <Bot {agent} size={44} state="waiting" />
    <div class="min-w-0 flex-1">
      <h2 class="text-18 font-semibold max-mid:text-16" {id}>{t.requestNames[approval.kind]}</h2>
      <p class="truncate text-13 text-muted">
        {narrow.current ? `${agent.name}, ${left.toLowerCase()}` : t.requests.by(agent.name, request.title)}
      </p>
      {#if stacked && !narrow.current}<p class="text-13 text-muted">{left}</p>{/if}
    </div>
    {#if !tight}
      <Tag tone={first ? 'orange' : 'field'}><Icon name="clock" size={14} />{left}</Tag>
    {/if}
  </div>

  {#if approval.reason}<p class="text-15 [overflow-wrap:anywhere]">{approval.reason}</p>{/if}
  <code class="command max-h-50">{approval.command ?? approval.target}</code>

  <AnswerButtons {approval} conversationId={request.conversationId} refuseLook="danger" more={open} {stacked} />
</article>

<style>
  .card {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 16px;
    padding: 22px;
    border: 1px solid var(--line);
    border-radius: 26px;
    background: var(--card);
  }

  .first {
    border: 1.5px solid var(--orange);
    box-shadow: 0 12px 32px #f060101f;
  }

  @media (width < 820px) {
    .card {
      gap: 12px;
      padding: 16px;
      border-radius: 24px;
      background: var(--panel);
    }
  }
</style>
