<script lang="ts">
  import { t } from '../lib/page-texts'
  import { codeDigits } from '../lib/session'
  import Field from './Field.svelte'

  type Props = { code: string; label?: string }
  let { code = $bindable(), label = t.terminal.code }: Props = $props()
</script>

<!-- The code of the window of the program, asked again before what is sensitive. -->
<Field {label}>
  {#snippet children(field)}
    <input
      class="control h-12 max-mid:text-16"
      inputmode="numeric"
      autocomplete="one-time-code"
      required
      {...field}
      bind:value={() => code, (typed) => (code = codeDigits(typed))}
    />
  {/snippet}
</Field>
