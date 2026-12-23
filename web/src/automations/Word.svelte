<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'value'> & { value: string }
  let { value = $bindable(), class: extra, ...rest }: Props = $props()
</script>

<!-- A part of the sentence that the person writes: it grows with what is in it. -->
<input
  class={['field-sizing-content h-8.5 max-w-full min-w-20 rounded-xl bg-field px-3 text-16 font-semibold text-ellipsis placeholder:font-normal placeholder:text-muted max-mid:h-11', extra]}
  autocomplete="off"
  bind:value
  {...rest}
/>
