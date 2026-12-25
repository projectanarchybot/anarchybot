<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import AgentToggles from '../ui/AgentToggles.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import NameField from '../ui/NameField.svelte'
  import KeyShown from './KeyShown.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let name = $state('')
  let bots = $state<string[]>([])
  let end = $state('')
  /** Shown once, and gone with the window. */
  let made = $state.raw<{ key: string; address: string }>()

  function make() {
    if (name.trim() === '' || bots.length === 0) return
    // The whole of the day chosen counts.
    const until = end ? new Date(`${end}T23:59:59.999`).getTime() : undefined
    void asking.run(async () => (made = await app.ask({ type: 'makeAppKey', name: name.trim(), bots, ...(until !== undefined && { until }) })))
  }
</script>

{#if made}
  <KeyShown title={name.trim()} how={t.care.apps.made} keyName={t.care.apps.key} addressName={t.care.apps.address} {...made} {onclose} />
{:else}
  <Dialog title={t.care.apps.give} submitLabel={t.care.apps.make} busy={asking.busy} {onclose} onsubmit={make}>
    <div class="flex flex-col gap-4">
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      <NameField bind:value={name} maxlength={60} />
      <AgentToggles label={t.care.apps.bots} bind:agentIds={bots} />
      <Field label={t.care.apps.end}>
        {#snippet children(field)}
          <input type="date" class="control h-12 max-mid:text-16" min={dateOf(Date.now())} {...field} bind:value={end} />
        {/snippet}
      </Field>
    </div>
  </Dialog>
{/if}
