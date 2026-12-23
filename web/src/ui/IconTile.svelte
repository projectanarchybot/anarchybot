<script lang="ts">
  import Icon from './Icon.svelte'
  import type { IconSource } from './icons'

  const TONES = {
    field: 'bg-field',
    blue: 'bg-blue-soft text-blue-ink',
    orange: 'bg-orange-soft text-orange-ink',
    violet: 'bg-violet-soft text-violet-ink',
    red: 'bg-red-soft text-red-ink',
    green: 'bg-green-soft text-green-ink',
    pink: 'bg-pink-soft text-pink-ink',
    yellow: 'bg-yellow-soft text-yellow-ink',
    pillGreen: 'bg-pill-green-soft text-pill-green',
    pillOrange: 'bg-pill-orange-soft text-pill-orange',
  }

  /** A drawing, or the first letter of who it stands for. */
  type Props = { icon?: IconSource; letter?: string; tone: keyof typeof TONES; size?: number; round?: boolean }
  let { icon, letter, tone, size = 36, round = false }: Props = $props()
</script>

<span
  class={['flex flex-none items-center justify-center', round ? 'rounded-full' : 'rounded-xl', TONES[tone]]}
  style:width="{size}px"
  style:height="{size}px"
>
  {#if icon}<Icon name={icon} size={size / 2} />{:else}<span class="font-semibold" aria-hidden="true">{letter}</span>{/if}
</span>
