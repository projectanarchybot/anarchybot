<script lang="ts">
  type Props = { value: number; class?: string }
  let { value, class: extra }: Props = $props()
</script>

<!-- How many are waiting for the person. -->
<span class={['flex h-5.5 min-w-5.5 items-center justify-center rounded-full bg-orange-soft px-1.5 text-12 font-semibold text-orange-ink', extra]}>
  {value}
</span>
