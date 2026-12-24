<script module lang="ts">
  import { later } from '../lib/lazy'

  // Only in the complete mode, under an answer that ended.
  const took = later(() => import('./Took.svelte'))
</script>

<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { duration } from '../lib/format'
  import type { AnswerTimes, Step } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import LineCount from '../ui/LineCount.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { doing } from './describe'

  /** `opened`: asked for, so a phone does not fold them again. */
  type Props = { steps: Step[]; spent?: AnswerTimes; opened?: boolean }
  let { steps, spent, opened = false }: Props = $props()

  const app = useApp()

  const last = $derived(steps.at(-1))
</script>

{#snippet mark(status: Step['status'])}
  {#if status === 'running'}
    <span class="flex text-blue"><Spinner label={t.stepStatus.running} /></span>
  {:else}
    <span
      class={['flex size-5 flex-none items-center justify-center rounded-full text-white', status === 'done' ? 'bg-green' : 'bg-red']}
      role="img"
      aria-label={t.stepStatus[status]}
    >
      <Icon name={status === 'done' ? 'check' : 'x'} size={13} />
    </span>
  {/if}
{/snippet}

{#snippet list()}
  <ul class="flex flex-col gap-0.5">
    {#each steps as step (step.id)}
      <li class="flex min-h-7 items-center gap-2.5">
        {@render mark(step.status)}
        {const label = $derived(doing(step, step.status))}
        <span class="min-w-0 flex-1 truncate" title={label}>{label}</span>
        {#if step.added !== undefined || step.removed !== undefined}
          <LineCount added={step.added ?? 0} removed={step.removed ?? 0} class="gap-1.5 text-13 font-medium" />
        {:else if step.tookMs !== undefined}
          <span class="text-13 text-muted tabular-nums">{duration(step.tookMs)}</span>
        {/if}
      </li>
    {/each}
  </ul>
  {#if spent && app.advanced}
    {#await took() then { default: Took }}<Took {spent} />{/await}
  {/if}
{/snippet}

{#if narrow.current && steps.length > 1 && last}
  <details class="group rounded-[18px] surface px-3.5" open={opened}>
    <summary class="flex h-12 cursor-pointer list-none items-center gap-2.5 [&::-webkit-details-marker]:hidden">
      {@render mark(last.status)}
      <span class="min-w-0 flex-1 truncate">{t.stepsDone(steps.length)}</span>
      <Icon name="chevronDown" class="text-muted transition-transform duration-200 group-open:rotate-180" />
    </summary>
    <div class="pb-2.5">{@render list()}</div>
  </details>
{:else}
  <div class="rounded-[16px] border border-line px-3.5 py-2.5 max-mid:bg-panel">{@render list()}</div>
{/if}
