<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import Field from '../ui/Field.svelte'

  type Props = Omit<HTMLInputAttributes, 'value'> & { label: string; value: string; help?: string }
  let { label, value = $bindable(), help, ...rest }: Props = $props()
</script>

<div class="flex flex-col gap-2">
  <Field {label}>
    {#snippet children(field)}
      <input class="control h-12 text-16" autocapitalize="off" spellcheck="false" {...field} {...rest} bind:value />
    {/snippet}
  </Field>
  {#if help}<p class="text-13 text-muted">{help}</p>{/if}
</div>
