<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import Count from './Count.svelte'
  import Icon from './Icon.svelte'
  import IconTile from './IconTile.svelte'
  import type { IconSource } from './icons'
  import { more } from './moreIcons'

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
  }
  let { href, onclick, icon, tone, title, note, count = 0 }: Props = $props()

  const LOOK = 'flex h-17 w-full items-center gap-3 rounded-3xl px-3.5 text-left'
</script>

{#snippet words()}
  <IconTile {icon} {tone} size={38} />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="text-15 font-medium">{title}</span>
    {#if note}<span class="truncate text-13 text-muted">{note}</span>{/if}
  </span>
  {#if count > 0}<Count value={count} />{:else}<Icon name={more.chevronRight} class="text-muted" />{/if}
{/snippet}

<!-- One place to go, in a list of them. -->
{#if href}
  <a {href} class={LOOK}>{@render words()}</a>
{:else}
  <button type="button" class={LOOK} {onclick}>{@render words()}</button>
{/if}
