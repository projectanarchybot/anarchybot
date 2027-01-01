<script lang="ts">
  import type { ComponentProps, Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import Count from './Count.svelte'
  import Icon from './Icon.svelte'
  import IconTile from './IconTile.svelte'
  import type { IconSource } from './icons'
  import { more } from './moreIcons'
  import Tag from './Tag.svelte'

  type Props = {
    /** Absent where it opens a window of the page instead. */
    href?: string
    onclick?: () => void
    icon: IconSource
    tone: ComponentProps<typeof IconTile>['tone']
    title: string
    /** How it stands, without opening it, or what is in it. */
    note?: string
    /** Things in it that need the person. */
    count?: number
    /** What is new in it, in a word. */
    tag?: string
    /** Drawn in place of the icon: a face, where the row is of a person. */
    lead?: Snippet
    /** The note goes on to a second line, where it is a sentence that must be read whole. */
    wrap?: boolean
    /** A section of the settings, as drawn: a stronger name, and on a phone a lower row, where what is new is a dot. */
    entry?: boolean
  }
  let { href, onclick, icon, tone, title, note, count = 0, tag, lead, wrap = false, entry = false }: Props = $props()

  const small = $derived(entry && narrow.current)
  const LOOK = $derived([
    'flex w-full items-center text-left',
    entry ? 'h-16 gap-3.5 rounded-2xl px-2.5 max-mid:h-13' : 'h-17 gap-3 rounded-3xl px-3.5',
  ])
</script>

{#snippet words()}
  {#if lead}{@render lead()}{:else}<IconTile {icon} {tone} size={entry ? (small ? 32 : 40) : 38} />{/if}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class={[entry ? 'font-semibold' : 'font-medium', small ? 'text-14' : 'text-15']}>{title}</span>
    {#if note}<span class={['text-muted', small ? 'text-12' : 'text-13', wrap && !entry ? 'line-clamp-2' : 'truncate']}>{note}</span>{/if}
  </span>
  {#if tag && small}
    <span class="size-2.5 flex-none rounded-full bg-orange"><span class="sr-only">{tag}</span></span>
  {:else if tag}
    <Tag tone="orange">{tag}</Tag>
  {/if}
  {#if count > 0}<Count value={count} />{:else}<Icon name={more.chevronRight} class="text-muted" />{/if}
{/snippet}

<!-- One place to go, in a list of them. -->
{#if href}
  <a {href} class={LOOK}>{@render words()}</a>
{:else}
  <button type="button" class={LOOK} {onclick}>{@render words()}</button>
{/if}
