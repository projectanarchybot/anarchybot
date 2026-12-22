<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = { children: Snippet; class?: string }
  let { children, class: extra }: Props = $props()
</script>

<!-- Something that did not work, said as soon as it happens. -->
<p class={['flex-none rounded-[14px] bg-red-soft px-4 py-3 text-red-ink', extra]} role="alert">{@render children()}</p>
