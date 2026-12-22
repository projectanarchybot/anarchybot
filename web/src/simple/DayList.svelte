<script lang="ts">
  import type { Snippet } from 'svelte'
  import { timeOfDay } from '../lib/format'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { Entry } from './day'

  /** `doing` is what is being done this moment, which stands between what ended and what is to come. */
  type Props = { ended: Entry[]; coming: Entry[]; doing: Snippet }
  let { ended, coming, doing }: Props = $props()
</script>

{#snippet line(entry: Entry)}
  {const past = $derived(entry.state !== 'coming')}
  <li>
    <svelte:element
      this={entry.conversationId ? 'a' : 'div'}
      href={entry.conversationId && conversationHref(entry.conversationId)}
      class="flex min-h-14 items-center gap-4 max-mid:gap-3"
    >
      <time class={['w-13 flex-none text-14 font-medium tabular-nums max-mid:w-11', past && 'text-muted']}>{timeOfDay(entry.at)}</time>
      {#if entry.state === 'done'}
        <span class="flex w-9 flex-none justify-center">
          <span class="flex size-6 items-center justify-center rounded-full bg-green-soft text-green-ink"><Icon name="check" size={14} /></span>
        </span>
      {:else if entry.state === 'failed'}
        <IconTile icon="x" tone="red" />
      {:else}
        <IconTile icon={entry.from === 'routine' ? 'repeat' : 'messageCircle'} tone="violet" />
      {/if}
      <span class="flex min-w-0 flex-1 flex-col">
        <span class={['truncate text-15', past ? 'text-muted' : 'font-semibold']}>{entry.title}</span>
        <span class="truncate text-14 text-muted">
          {entry.from === 'routine' ? t.home.routine : t.home.conversation}{entry.state === 'failed' ? `, ${t.home.failed}` : ''}
          {#if entry.state === 'done'}<span class="sr-only">, {t.home.done}</span>{/if}
        </span>
      </span>
    </svelte:element>
  </li>
{/snippet}

<ul class="flex flex-col gap-2">
  {#each ended as entry (entry.id)}
    {@render line(entry)}
  {/each}
  {@render doing()}
  {#each coming as entry (entry.id)}
    {@render line(entry)}
  {/each}
</ul>
