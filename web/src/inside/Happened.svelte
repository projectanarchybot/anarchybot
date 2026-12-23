<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'

  type Props = {
    icon?: IconSource
    /** Who it is about, drawn in the place of the icon. */
    agent?: Agent
    text: string
    /** What it is about, said strongly. */
    strong: string
    /** It is a name the server writes small. */
    capital?: boolean
    /** Given to one that opens more. */
    onclick?: () => void
    opened?: boolean
  }
  let { icon, agent, text, strong, capital, onclick, opened }: Props = $props()

  const LOOK = 'flex min-h-7.5 items-center gap-2 text-left text-13'
</script>

<!-- What happened, in a thin line, from what was recorded of it. -->
{#snippet line()}
  {#if agent}<Bot {agent} size={22} />{:else if icon}<Icon name={icon} size={16} class="text-muted" />{/if}
  <span class="text-muted">{text}</span>
  <span class={['min-w-0 truncate font-semibold', capital && 'first-letter:uppercase']}>{strong}</span>
  {#if onclick}<Icon name={more.chevronRight} size={14} class={opened ? 'rotate-90 text-muted' : 'text-muted'} />{/if}
{/snippet}

{#if onclick}
  <button type="button" class={LOOK} aria-expanded={opened} {onclick}>{@render line()}</button>
{:else}
  <p class={LOOK}>{@render line()}</p>
{/if}
