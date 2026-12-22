<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import type { Answer, Approval } from '../lib/protocol'
  import { t } from '../lib/texts'
  import ActionButton from '../ui/ActionButton.svelte'
  import Icon from '../ui/Icon.svelte'

  type Props = {
    approval: Approval
    /** Set once the server confirms the answer, whoever gave it. */
    answered: Answer | undefined
    onanswer: (answer: Answer) => void
    /** The card showed the result and is gone from view. */
    onleave: () => void
  }
  let { approval, answered, onanswer, onleave }: Props = $props()

  let sent = $state<Answer | undefined>()
  const answer = $derived(answered ?? sent)
  const phase = $derived(answered && answered !== 'refuse' ? 'done' : sent && sent !== 'refuse' ? 'busy' : 'idle')

  function reply(value: Answer) {
    if (answer) return
    sent = value
    onanswer(value)
  }
</script>

{#snippet authorize(size: string)}
  <ActionButton
    label={t.authorize}
    busyLabel={t.sendingAnswer}
    doneLabel={t.authorized}
    {phase}
    class={size}
    onclick={() => reply('once')}
  />
{/snippet}

{#snippet refuse(size: string)}
  <button type="button" class={['rounded-full font-medium', size]} aria-disabled={answer !== undefined} onclick={() => reply('refuse')}>
    {t.refuse}
  </button>
{/snippet}

<section
  class={['card', answered && 'leaving']}
  aria-label={approval.title}
  onanimationend={(event) => answered && event.target === event.currentTarget && onleave()}
>
  <div class="flex items-center gap-3">
    <span class="flex size-9 flex-none items-center justify-center rounded-full bg-orange-soft text-orange-ink max-mid:hidden">
      <Icon name="hand" />
    </span>
    <div class="min-w-0">
      <h3 class="text-16 font-semibold">{approval.title}</h3>
      <p class="text-13 text-muted max-mid:hidden">{approval.consequence}</p>
    </div>
  </div>

  <!-- Always whole, however long: the person answers for exactly this. -->
  <code class="command">{approval.command}</code>

  {#if narrow.current}
    <div class="flex gap-2">
      {@render refuse('h-12 flex-1 border border-line bg-panel')}
      {@render authorize('h-12 flex-1 [--half:24px]')}
    </div>
  {:else}
    <div class="flex items-center gap-2">
      {@render authorize('h-10 px-4.5')}
      <button
        type="button"
        class="h-10 rounded-full border border-line bg-panel px-4.5 font-medium"
        aria-disabled={answer !== undefined}
        onclick={() => reply('always')}
      >
        {t.authorizeAlways}
      </button>
      <span class="flex-1"></span>
      {@render refuse('h-10 px-4.5 text-muted')}
    </div>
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

  .command {
    max-height: 200px;
    overflow: auto;
    padding: 12px 16px;
    border-radius: 12px;
    background: var(--field);
    font-family: var(--font-mono);
    font-size: 13px;
    line-height: 20px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* Long enough to see that it worked. */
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
