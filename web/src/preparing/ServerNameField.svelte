<script lang="ts">
  import { t } from '../lib/page-texts'
  import Field from '../ui/Field.svelte'

  type Props = {
    value: string
    /** What the server goes by while the field is left empty. */
    computer?: string
    failure?: string
    onchange?: () => void
  }
  let { value = $bindable(), computer, failure, onchange }: Props = $props()

  const words = $derived(t.preparing.server)
</script>

<Field label={words.name} help={words.help} helpBelow error={failure}>
  {#snippet children(field)}
    <input class="control h-12 max-mid:text-16" autocomplete="off" maxlength="40" placeholder={computer ?? words.unnamed} {...field} bind:value {onchange} />
  {/snippet}
</Field>
