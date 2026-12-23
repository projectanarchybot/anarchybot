<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { ConnectorUse } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Field from '../ui/Field.svelte'

  type Props = { id: string }
  let { id }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let used = $state.raw<ConnectorUse>()

  const read = (uses: ConnectorUse[]) => (used = uses.find((one) => one.id === id))
  onMount(() => void asking.run(async () => read((await app.ask({ type: 'connectorUses' })).uses)))

  /** Kept as soon as it is typed, as a switch is: an empty field has no limit. */
  function limit(typed: string) {
    const most = Math.floor(Number(typed))
    void asking.run(async () => read((await app.ask({ type: 'limitConnector', id, ...(most > 0 && { limit: most }) })).uses))
  }
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#if used}
  <Field label={t.care.use.limit}>
    {#snippet children(field)}
      <input
        class="control h-12 max-mid:text-16"
        type="number"
        min="1"
        inputmode="numeric"
        {...field}
        value={used?.limit ?? ''}
        onchange={(event) => limit(event.currentTarget.value)}
      />
      <p class="text-13 text-muted">{t.care.use.month(used?.calls ?? 0)}</p>
    {/snippet}
  </Field>
{/if}
