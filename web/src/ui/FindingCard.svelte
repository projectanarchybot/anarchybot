<!-- Something a look over what is kept found, which only the person settles. -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { AgentColor } from '../lib/protocol'
  import Button from './Button.svelte'
  import IconTile from './IconTile.svelte'
  import type { IconSource } from './icons'

  type Answer = { label: string; run: () => void; busy?: boolean }
  type Props = {
    icon: IconSource
    tone: AgentColor
    title: string
    /** What was found, one row each. */
    lines?: { key: string; text: string; note?: string }[]
    /** Makes each row a choice of its own. */
    choose?: { run: (key: string) => void; disabled: boolean }
    /** Leaves things as they are. */
    keep?: Answer
    /** Does what the finding suggests. */
    act?: Answer
    children?: Snippet
  }
  let { icon, tone, title, lines = [], choose, keep, act, children }: Props = $props()
</script>

{#snippet said(line: { text: string; note?: string })}
  <span class="flex min-w-0 flex-1 flex-col py-2">
    <span class="font-semibold [overflow-wrap:anywhere]">{line.text}</span>
    {#if line.note !== undefined}<span class="text-13 text-muted">{line.note}</span>{/if}
  </span>
{/snippet}

<article class="aside-card">
  <div class="flex items-center gap-3">
    <IconTile {icon} {tone} />
    <h2 class="min-w-0 flex-1 text-16 font-semibold">{title}</h2>
  </div>
  {#if choose}
    {#each lines as line (line.key)}
      <button type="button" class="finding-row" disabled={choose.disabled} onclick={() => choose.run(line.key)}>
        <span class="size-4.5 flex-none rounded-full border-2 border-muted" aria-hidden="true"></span>
        {@render said(line)}
      </button>
    {/each}
  {:else if lines.length > 0}
    <ul class="flex flex-col gap-3">
      {#each lines as line (line.key)}
        <li class="finding-row">
          <span class="size-1 flex-none rounded-full bg-muted" aria-hidden="true"></span>
          {@render said(line)}
        </li>
      {/each}
    </ul>
  {/if}
  {@render children?.()}
  {#if keep || act}
    <div class="flex gap-2">
      {#if keep}<Button class="h-11 flex-1" disabled={keep.busy} onclick={keep.run}>{keep.label}</Button>{/if}
      {#if act}<Button look="strong" class="h-11 flex-1" disabled={act.busy} onclick={act.run}>{act.label}</Button>{/if}
    </div>
  {/if}
</article>
