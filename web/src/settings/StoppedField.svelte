<script lang="ts">
  import { t } from '../lib/page-texts'
  import Field from '../ui/Field.svelte'

  /** Where the browser stopped, typed by hand when the way back from signing in failed. */
  let { value = $bindable() }: { value: string } = $props()
</script>

<Field label={t.connectors.stopped}>
  {#snippet children(field)}
    <input class="control h-12 max-mid:text-16" autocomplete="off" spellcheck="false" placeholder={t.connectors.stoppedPlaceholder} {...field} bind:value />
  {/snippet}
</Field>
