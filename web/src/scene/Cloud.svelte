<script lang="ts">
  type Props = { x: number; y: number; k: number; fill: string }
  let { x, y, k, fill }: Props = $props()
</script>

<path d="M8 20A8 8 0 0 1 9 4.5A11 11 0 0 1 30 6A8 8 0 0 1 44 10A5.5 5.5 0 0 1 43 20Z" transform="translate({x} {y}) scale({k})" {fill} />
