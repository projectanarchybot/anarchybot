<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'

  type Props = {
    number: number
    title: string
    detail: string
    /** Set once chosen: what was chosen, and how the step is then called. */
    done?: { title: string; choice: string }
    /** The one to choose next. */
    current: boolean
    children: Snippet
  }
  let { number, title, detail, done, current, children }: Props = $props()

  const id = $props.id()
</script>

{#snippet mark()}
  <span
    class={[
      'flex size-7 flex-none items-center justify-center rounded-full text-13 font-semibold',
      done ? 'bg-green text-white' : current ? 'bg-blue text-white' : 'bg-field text-muted',
    ]}
  >
    {#if done}<Icon name="check" size={16} /><span class="sr-only">{t.stepStatus.done}</span>{:else}{number}{/if}
  </span>
{/snippet}

<!-- With room the three stand side by side. On a phone only the one to choose is open. -->
{#if !narrow.current}
  <section class={['step', current && 'current']} aria-labelledby={id}>
    <div class="flex flex-col gap-2.5">
      <h2 class="flex items-center gap-3 text-18 font-semibold" {id}>{@render mark()}{title}</h2>
      <p class="text-muted">{detail}</p>
    </div>
    {@render children()}
  </section>
{:else if done}
  <details class="flex-none rounded-[22px] surface px-4">
    <summary class="flex h-17 cursor-pointer list-none items-center gap-3 [&::-webkit-details-marker]:hidden">
      {@render mark()}
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="text-15 font-semibold">{done.title}</span>
        <span class="truncate text-13 text-muted">{done.choice}</span>
      </span>
      <Icon name="chevronDown" class="text-muted" />
    </summary>
    <div class="flex flex-col gap-4 pb-4">{@render children()}</div>
  </details>
{:else if current}
  <section class="step current" aria-labelledby={id}>
    <h2 class="text-18 font-semibold" {id}>{title}</h2>
    {@render children()}
  </section>
{:else}
  <div class="flex h-17 flex-none items-center gap-3 rounded-[22px] surface px-4">
    {@render mark()}
    <span class="text-15 font-semibold text-muted">{title}</span>
  </div>
{/if}

<style>
  .step {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    gap: 20px;
    min-width: 0;
    min-height: 468px;
    padding: 24px;
    border: 1px solid var(--line);
    border-radius: 28px;
    background: var(--panel);
  }

  .current {
    border: 2px solid var(--blue);
    box-shadow: 0 18px 48px #1f6feb1f;
  }

  @media (width < 820px) {
    .step {
      flex: none;
      gap: 16px;
      min-height: 0;
      padding: 20px;
    }
  }
</style>
