<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import Field from '../ui/Field.svelte'

  type Props = Pick<HTMLInputAttributes, 'inputmode' | 'maxlength' | 'placeholder' | 'required'> & { label: string; value: string }
  let { label, value = $bindable(), ...rest }: Props = $props()
</script>

<!-- A line of text the browser neither fills nor keeps: these are the person's own values. -->
<Field {label}>
  {#snippet children(field)}
    <input class="control h-12 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" {...rest} {...field} bind:value />
  {/snippet}
</Field>
