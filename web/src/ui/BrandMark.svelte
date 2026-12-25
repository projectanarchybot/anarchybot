<script lang="ts">
  import type { ComponentProps } from 'svelte'
  import IconTile from './IconTile.svelte'

  /** The mark of a company as it published it or, where there is none, the drawing of what the thing is. */
  type Props = { src: string | undefined; other?: Pick<ComponentProps<typeof IconTile>, 'icon' | 'tone'>; size?: number }
  let { src, other, size = 36 }: Props = $props()
</script>

{#if src}
  <!-- The name is always written next to it. -->
  <img class="flex-none rounded-[24%] outline -outline-offset-1 outline-line" {src} width={size} height={size} alt="" draggable="false" />
{:else if other}
  <IconTile icon={other.icon} tone={other.tone} {size} />
{/if}
