<script lang="ts">
  import type { PhoneLink } from '../lib/protocol'

  /** The picture of a link a camera reads. `label` is what a screen reader hears of it. */
  let { link, label }: { link: PhoneLink; label: string } = $props()
</script>

<svg class="size-44 rounded-2xl bg-white text-[#101214]" viewBox="-2 -2 {link.side + 4} {link.side + 4}" role="img" aria-label={label}>
  <path d={link.path} fill="currentColor" shape-rendering="crispEdges" />
</svg>
