<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { qr } from '../lib/qr'

  type Props = { drawn: ReturnType<typeof qr>; class: string }
  let { drawn, class: size }: Props = $props()
</script>

<!-- Dark on light in both themes, as a camera expects. -->
<div class="flex-none rounded-[18px] border border-line bg-white p-3.5">
  <svg class={size} viewBox="0 0 {drawn.size} {drawn.size}" shape-rendering="crispEdges" role="img" aria-label={t.places.pairQr}>
    <path d={drawn.path} fill="#101214" />
  </svg>
</div>
