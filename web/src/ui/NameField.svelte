<script lang="ts">
  import { t } from '../lib/page-texts'
  import Field from './Field.svelte'

  type Props = { value: string; maxlength?: number }
  let { value = $bindable(), maxlength }: Props = $props()
</script>

<!-- What something is called, asked in a dialog, where the typing starts. -->
<Field label={t.form.name}>
  {#snippet children(field)}
    <input class="control h-12 max-mid:text-16" autocomplete="off" required data-autofocus {maxlength} {...field} bind:value />
  {/snippet}
</Field>
