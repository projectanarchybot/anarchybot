<script lang="ts">
  import type { FieldAttributes } from './Field.svelte'

  type Props = { field: FieldAttributes; value: string; placeholder?: string }
  let { field, value = $bindable(), placeholder }: Props = $props()
</script>

<!-- A key or password: never shown, never offered to be kept by the browser. -->
<input class="control h-12 max-mid:text-16" type="password" autocomplete="off" autocapitalize="off" spellcheck="false" {placeholder} {...field} bind:value />
