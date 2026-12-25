<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Agent, Approval } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import { titleOfForm } from '../sites/title'
  import { linesOf, lookOf, titleOf, verbOf } from './adjusted'
  import AnswerButtons from './AnswerButtons.svelte'
  import { reasonOf } from './reason'

  type Props = {
    approval: Approval
    agent: Agent
    /** The card showed the result and is gone from view. */
    onleave: () => void
    /** In the conversation the person may say they did not understand. In a call they just ask. */
    explainable?: boolean
  }
  let { approval, agent, onleave, explainable = false }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** As often as the server lets one request be said again. */
  const MOST_EXPLAINED = 2
  const unclear = $derived(explainable && app.participates && !approval.answer && (approval.explained?.length ?? 0) < MOST_EXPLAINED)

  const change = $derived(approval.change)
  const form = $derived(titleOfForm(approval))
  const whereabouts = $derived(approval.kind === 'location')
  const title = $derived(
    whereabouts
      ? t.location.title
      : (form ?? (change ? titleOf(change) : t.wants(agent.name, t.requestNames[approval.kind]))),
  )
</script>

{#snippet notUnderstood()}
  {#if unclear}
    <!-- At the side the words start on, in a row of buttons or under them. -->
    <div class="flex">
      <Button look="quiet" class="h-11 px-3" inert={asking.busy} onclick={() => void asking.run(() => app.ask({ type: 'explain', approvalId: approval.id }))}>
        {asking.busy ? t.said.explaining : t.said.notUnderstood}
      </Button>
      <!-- Not on the button's own words: a status inside one takes its name away. -->
      <span class="sr-only" role="status">{asking.busy ? t.said.explaining : ''}</span>
    </div>
  {/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{/snippet}

<!-- What the bot says in other words is read above the request, which waits as it was. -->
<div class="contents" aria-live="polite">
  {#each approval.explained ?? [] as said, at (at)}
    <p class="whitespace-pre-wrap [overflow-wrap:anywhere]">{said}</p>
  {/each}
</div>

<section
  class={['card', (change || whereabouts) && 'plain', approval.answer && 'leaving']}
  aria-label={title}
  onanimationend={(event) => approval.answer && event.target === event.currentTarget && onleave()}
>
  {#if change}
    {const look = $derived(lookOf(change.setting))}
    <div class="flex items-center gap-3">
      <Icon name={look.icon} color={look.color} size={32} />
      <h3 class="min-w-0 flex-1 text-16 leading-[22px] font-semibold [overflow-wrap:anywhere]">{title}</h3>
    </div>

    <dl>
      {#each linesOf(change) as line, at (at)}
        <div class="flex min-h-7 items-center gap-2 text-13 leading-[18px]">
          <dt class="min-w-0 flex-1 text-muted">{line.label}</dt>
          <dd class="flex min-w-0 items-center gap-2 [overflow-wrap:anywhere]">
            {#if line.before !== undefined}
              <span class="text-muted">{line.before}</span>
              <Icon name={more.arrowRight} size={14} class="text-muted" />
            {/if}
            <span class="font-semibold">{line.after}</span>
          </dd>
        </div>
      {/each}
    </dl>

    <AnswerButtons {approval} pair={{ allow: verbOf(change), refuse: t.adjust.notNow }} more={notUnderstood} />
  {:else if whereabouts}
    <div class="flex items-center gap-3">
      <Bot {agent} size={40} state="waiting" />
      <div class="min-w-0">
        <h3 class="text-16 leading-[22px] font-semibold">{title}</h3>
        <p class="text-13 leading-[18px] text-muted [overflow-wrap:anywhere]">{approval.reason}</p>
      </div>
    </div>
    <AnswerButtons {approval} more={notUnderstood} />
  {:else if approval.kind === 'confirm'}
    <div class="flex items-center gap-3">
      <span class="max-mid:hidden"><IconTile icon="hand" tone="orange" /></span>
      <div class="min-w-0">
        <h3 class="text-16 font-semibold [overflow-wrap:anywhere]">{title}</h3>
        <p class="text-13 text-muted">{t.confirm.filled}</p>
      </div>
    </div>
    <AnswerButtons {approval} more={notUnderstood} />
  {:else if form}
    <h3 class="text-16 leading-[22px] font-semibold [overflow-wrap:anywhere]">{title}</h3>
    <AnswerButtons {approval} more={notUnderstood} />
  {:else}
    <div class="flex items-center gap-3">
      <span class="max-mid:hidden"><IconTile icon="hand" tone="orange" /></span>
      <div class="min-w-0">
        <h3 class="text-16 font-semibold">{title}</h3>
        {#if reasonOf(approval)}<p class="text-13 text-muted [overflow-wrap:anywhere]">{reasonOf(approval)}</p>{/if}
        {#if approval.cost !== undefined}<p class="text-13 text-muted [overflow-wrap:anywhere]">{t.spends(approval.cost)}</p>{/if}
      </div>
    </div>

    <!-- Always whole, however long: the person answers for exactly this. -->
    <code class="command max-h-50">{approval.command ?? approval.target}</code>

    <AnswerButtons {approval} more={notUnderstood} />
  {/if}
</section>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px;
    border: 1.5px solid var(--orange);
    border-radius: 22px;
    background: var(--card);
    box-shadow: 0 10px 28px #f060101f;
  }

  @media (width < 820px) {
    .card {
      gap: 12px;
      padding: 16px;
      border-radius: 24px;
      background: var(--panel);
    }
  }

  /* A change is read, and a place asked for is no warning. */
  .plain {
    gap: 12px;
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: 22px;
    background: var(--card);
    box-shadow: none;
  }

  /* Long enough to see what was decided. */
  .leaving {
    animation: leave 200ms ease-in 700ms forwards;
  }

  @keyframes leave {
    to {
      opacity: 0;
      transform: scale(0.98);
    }
  }
</style>
