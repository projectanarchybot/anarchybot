<script lang="ts">
  /** How much of something is taken, as a ring. */
  let { percent, size }: { percent: number; size: number } = $props()
</script>

<svg class="flex-none -rotate-90" width={size} height={size} viewBox="0 0 {size} {size}" aria-hidden="true">
  <circle class="stroke-line" cx={size / 2} cy={size / 2} r={size / 2 - 2} fill="none" stroke-width="3" />
  <circle
    class="stroke-blue"
    cx={size / 2}
    cy={size / 2}
    r={size / 2 - 2}
    fill="none"
    stroke-width="3"
    stroke-linecap="round"
    pathLength="100"
    stroke-dasharray="{percent} 100"
  />
</svg>
