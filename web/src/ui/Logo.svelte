<script lang="ts">
  type Props = { size?: number }
  let { size = 36 }: Props = $props()
</script>

<span
  class="flex flex-none items-center justify-center bg-strong text-on-strong"
  style:width="{size}px"
  style:height="{size}px"
  style:border-radius="{size / 3}px"
  aria-hidden="true"
>
  <svg viewBox="0 0 36 36" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round">
    <path d="M11.4 25.1 18 8l6.6 17.1M7.9 19.6h20.2" />
  </svg>
</span>
