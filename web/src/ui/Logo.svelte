<script lang="ts">
  type Props = { size?: number }
  let { size = 36 }: Props = $props()
</script>

<!-- Five that work together, and nobody at the top. The same drawing is in public/icon.svg. -->
<svg class="flex-none text-ink" width={size} height={size} viewBox="4 4 88 88" aria-hidden="true">
  <circle cx="48" cy="21.2" r="10.7" fill="none" stroke="currentColor" stroke-width="5.6" />
  <circle class="fill-blue" cx="32.5" cy="48" r="13.5" />
  <circle class="fill-pink" cx="63.5" cy="48" r="13.5" />
  <circle class="fill-violet" cx="17" cy="74.8" r="13.5" />
  <circle class="fill-orange" cx="48" cy="74.8" r="13.5" />
  <circle class="fill-green" cx="79" cy="74.8" r="13.5" />
</svg>
