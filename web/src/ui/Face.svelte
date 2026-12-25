<script lang="ts">
  import type { InitialColor } from '../lib/protocol'

  /** A person, round: their photo, or else the first letter of their name on their colour. */
  type Props = { name: string; color?: InitialColor; src?: string; size: number }
  let { name, color = 'pink', src, size }: Props = $props()

  /** A photo taken away meanwhile is not found, and the letter stands in. */
  let broken = $state<string>()
  /** The first letter as it is read: an emoji or an accented letter is never cut in half. */
  const initial = $derived(new Intl.Segmenter().segment(name)[Symbol.iterator]().next().value?.segment ?? '')
</script>

<span
  class="flex flex-none items-center justify-center overflow-hidden rounded-full font-bold uppercase text-white"
  style:width="{size}px"
  style:height="{size}px"
  style:font-size="{Math.round(size * 0.42)}px"
  style:background="var(--initial-{color})"
  aria-hidden="true"
>
  {#if src && broken !== src}
    <img class="size-full object-cover" {src} alt="" onerror={() => (broken = src)} />
  {:else}
    {initial}
  {/if}
</span>
