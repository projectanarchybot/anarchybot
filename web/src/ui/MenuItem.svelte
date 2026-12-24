<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import Icon from './Icon.svelte'
  import type { IconSource } from './icons'

  type Props = {
    name: string
    icon?: IconSource
    /** Drawn in the place of the icon. */
    lead?: Snippet
    /** Said under the name. */
    sub?: string
    count?: number | string
    /** Drawn at its end, as the sign that it leads to more. */
    after?: IconSource
    /** It is where one is, or what was picked. */
    checked?: boolean
    /** Given to one that opens something beside the menu: whether it is open. */
    expanded?: boolean
    /** Something new is in it: said by these words. */
    news?: string
    danger?: boolean
    /** A line sets it apart from the one above. */
    ruled?: boolean
    href?: string
    /** What the `href` leads to is a file to keep. */
    download?: boolean
    onclick?: () => void
  }
  let { name, icon, lead, sub, count, after, checked, expanded, news, danger, ruled, href, download, onclick }: Props = $props()

  const look = $derived([
    'flex w-full items-center gap-3 rounded-2xl px-3.5 text-left font-medium hover:bg-field focus-visible:bg-field max-mid:gap-3.5 max-mid:text-16',
    sub ? 'min-h-14 max-mid:min-h-16' : 'h-11.5 max-mid:h-14',
    (checked || expanded) && 'bg-field',
    danger && 'text-red-ink',
  ])
</script>

{#snippet inside()}
  {#if lead}{@render lead()}{:else if icon}<Icon name={icon} size={narrow.current ? 20 : 18} />{/if}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate">{name}</span>
    {#if sub}<span class="truncate text-13 font-normal text-muted">{sub}</span>{/if}
  </span>
  {#if news}<span class="size-2 flex-none rounded-full bg-orange max-mid:size-2.25"><span class="sr-only">{news}</span></span>{/if}
  {#if count !== undefined}<span class="max-w-1/2 flex-none truncate text-13 font-normal text-muted tabular-nums first-letter:uppercase max-mid:text-14">{count}</span>{/if}
  {#if checked}<Icon name="check" size={18} class="text-blue-ink" />{/if}
  {#if after}<Icon name={after} size={narrow.current ? 16 : 15} class="text-muted" />{/if}
{/snippet}

<li>
  {#if ruled}<hr class="mx-3 my-1.5 border-line" />{/if}
  {#if href}
    <a class={look} aria-current={checked ? 'true' : undefined} {href} download={download ? '' : undefined} {onclick}>{@render inside()}</a>
  {:else}
    <button type="button" class={look} aria-current={checked ? 'true' : undefined} aria-expanded={expanded} {onclick}>{@render inside()}</button>
  {/if}
</li>
