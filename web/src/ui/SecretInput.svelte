<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import type { FieldAttributes } from './Field.svelte'

  type Props = Pick<HTMLInputAttributes, 'maxlength' | 'onchange' | 'onfocus' | 'required' | 'type' | 'class' | 'inputmode'> & {
    field: FieldAttributes
    value: string
    placeholder?: string
  }
  let { field, value = $bindable(), class: extra, ...rest }: Props = $props()
</script>

<!-- A key or password: never shown, never offered to be kept by the browser. -->
<input
  class={['control h-12 max-mid:text-16', extra]}
  type="password"
  autocomplete="off"
  autocapitalize="off"
  spellcheck="false"
  {...rest}
  {...field}
  bind:value
/>
