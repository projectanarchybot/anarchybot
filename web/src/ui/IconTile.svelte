<script lang="ts">
  import type { AgentColor } from '../lib/protocol'
  import Icon from './Icon.svelte'
  import type { IconSource } from './icons'

  /** What the signs of how things stand are drawn on. */
  const ROUNDS = {
    pillGreen: 'bg-pill-green-soft text-pill-green',
    pillOrange: 'bg-pill-orange-soft text-pill-orange',
  }

  type Props = { icon: IconSource; tone: AgentColor | 'red' | 'field' | keyof typeof ROUNDS; size?: number }
  let { icon, tone, size = 36 }: Props = $props()
</script>

{#if tone === 'pillGreen' || tone === 'pillOrange'}
  <span class={['flex flex-none items-center justify-center rounded-full', ROUNDS[tone]]} style:width="{size}px" style:height="{size}px">
    <Icon name={icon} size={size / 2} />
  </span>
{:else}
  <Icon name={icon} color={tone === 'field' ? undefined : tone} {size} class={tone === 'field' ? 'text-muted' : undefined} />
{/if}
