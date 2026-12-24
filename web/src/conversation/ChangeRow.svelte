<script lang="ts">
  import type { Agent, AgentColor } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconName } from '../ui/icons'

  type Props = {
    look: { icon: IconName; color: AgentColor | 'red' }
    /** Shown by its face instead, what is about one bot. */
    bot?: Agent | undefined
    title: string
    detail: string
    end?: { label: string; strong?: boolean; press: () => void } | undefined
  }
  let { look, bot, title, detail, end }: Props = $props()
</script>

<div class="flex min-h-16 flex-none items-center gap-3 rounded-[18px] bg-field px-3">
  {#if bot}<Bot agent={bot} size={36} state="resting" />{:else}<Icon name={look.icon} color={look.color} size={32} />{/if}
  <div class="min-w-0 flex-1">
    <p class="truncate text-14 leading-5 font-semibold">{title}</p>
    <p class="truncate text-13 leading-[18px] text-muted" role="status">{detail}</p>
  </div>
  {#if end}
    <Button look={end.strong ? 'strong' : 'quiet'} class={['h-11', end.strong ? 'px-4' : 'px-2']} aria-label="{end.label}: {title}" onclick={end.press}>{end.label}</Button>
  {/if}
</div>
