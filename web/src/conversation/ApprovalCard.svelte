<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Approval } from '../lib/protocol'
  import { t } from '../lib/texts'
  import IconTile from '../ui/IconTile.svelte'
  import AnswerButtons from './AnswerButtons.svelte'

  type Props = {
    approval: Approval
    agentName: string
    /** The card showed the result and is gone from view. */
    onleave: () => void
  }
  let { approval, agentName, onleave }: Props = $props()

  const app = useApp()
  const title = $derived(t.wants(agentName, t.requestNames[approval.kind]))
</script>

<section
  class={['card', approval.answer && 'leaving']}
  aria-label={title}
  onanimationend={(event) => approval.answer && event.target === event.currentTarget && onleave()}
>
  <div class="flex items-center gap-3">
    <span class="max-mid:hidden"><IconTile icon="hand" tone="orange" round /></span>
    <div class="min-w-0">
      <h3 class="text-16 font-semibold">{title}</h3>
      {#if approval.reason}<p class="text-13 text-muted [overflow-wrap:anywhere]">{approval.reason}</p>{/if}
    </div>
  </div>

  <!-- Always whole, however long: the person answers for exactly this. -->
  <code class="command max-h-50">{approval.command ?? approval.target}</code>

  <AnswerButtons {approval} conversationId={app.currentId ?? ''} />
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
