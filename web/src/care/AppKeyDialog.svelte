<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import AgentToggles from '../ui/AgentToggles.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import NameField from '../ui/NameField.svelte'
  import Window from '../ui/Window.svelte'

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
  <Window title={name.trim()} {onclose}>
    <p>{t.care.apps.made}</p>
    <div class="flex flex-col gap-1">
      <p class="font-medium">{t.care.apps.key}</p>
      <Command command={made.key} label={t.care.apps.copyKey} />
    </div>
    <div class="flex flex-col gap-1">
      <p class="font-medium">{t.care.apps.address}</p>
      <Command command={made.address} label={t.care.apps.copyAddress} />
    </div>
    {#snippet actions()}
      <Button look="strong" onclick={onclose}>{t.close}</Button>
    {/snippet}
  </Window>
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
