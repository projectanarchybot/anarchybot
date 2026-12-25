<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import IconTile from './IconTile.svelte'

  /** The mark of a company as it published it or, where there is none, the drawing of what the thing is. */
  /** `lazy` fetches the picture only as it comes near the screen, where there are many. */
  type Props = { src: string | undefined; other?: Pick<ComponentProps<typeof IconTile>, 'icon' | 'tone'>; size?: number; lazy?: boolean }
  let { src, other, size = 36, lazy = false }: Props = $props()
</script>

{#if src}
  <!-- The name is always written next to it. -->
  <img class="flex-none rounded-[24%] outline -outline-offset-1 outline-line" {src} width={size} height={size} alt="" draggable="false" loading={lazy ? 'lazy' : undefined} />
{:else if other}
  <IconTile icon={other.icon} tone={other.tone} {size} />
{/if}
