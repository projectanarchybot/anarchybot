<script lang="ts">
  type Props = { size?: number; label?: string }
  let { size = 20, label }: Props = $props()
</script>

<span
  class="flex-none animate-spin rounded-full border-2 border-current border-r-transparent"
  style:width="{size}px"
  style:height="{size}px"
  role={label ? 'img' : undefined}
  aria-label={label}
></span>
