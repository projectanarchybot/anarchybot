<script lang="ts">
  import type { ComponentProps, Snippet } from 'svelte'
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
  }
  let { href, onclick, icon, tone, title, note, count = 0, tag, lead, wrap = false }: Props = $props()

  const LOOK = 'flex h-17 w-full items-center gap-3 rounded-3xl px-3.5 text-left'
</script>

{#snippet words()}
  {#if lead}{@render lead()}{:else}<IconTile {icon} {tone} size={38} />{/if}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="text-15 font-medium">{title}</span>
    {#if note}<span class={['text-13 text-muted', wrap ? 'line-clamp-2' : 'truncate']}>{note}</span>{/if}
  </span>
  {#if tag}<Tag tone="orange">{tag}</Tag>{/if}
  {#if count > 0}<Count value={count} />{:else}<Icon name={more.chevronRight} class="text-muted" />{/if}
{/snippet}

<!-- One place to go, in a list of them. -->
{#if href}
  <a {href} class={LOOK}>{@render words()}</a>
{:else}
  <button type="button" class={LOOK} {onclick}>{@render words()}</button>
{/if}
