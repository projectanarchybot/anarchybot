<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Connector } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Switch from '../ui/Switch.svelte'

  /** Without a connector, adds one. */
  type Props = { connector?: Connector; onclose: () => void }
  let { connector, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let name = $state(untrack(() => connector?.name ?? ''))
  let address = $state(untrack(() => connector?.address ?? ''))
  let key = $state('')
  let on = $state(untrack(() => connector?.on ?? true))

  async function save() {
    if (name.trim() === '' || address.trim() === '') return
    const question = {
      type: 'putConnector',
      id: connector?.id ?? newId(),
      name: name.trim(),
      address: address.trim(),
      key: key || undefined,
      on,
    } as const
    if (await asking.run(() => app.change(question))) onclose()
  }

  async function remove(id: string) {
    if (await asking.run(() => app.change({ type: 'removeConnector', id }))) onclose()
  }
</script>

<Dialog
  title={connector ? t.connectors.change : t.connectors.add}
  submitLabel={t.form.save}
  busy={asking.busy}
  {onclose}
  onsubmit={save}
>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Field label={t.form.name}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" required data-autofocus {...field} bind:value={name} />
      {/snippet}
    </Field>
    <Field label={t.connectors.address}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" type="url" autocomplete="off" required placeholder="https://" {...field} bind:value={address} />
      {/snippet}
    </Field>
    <Field label={t.connectors.key}>
      {#snippet children(field)}
        <SecretInput {field} bind:value={key} placeholder={connector ? t.keepEmpty : t.connectors.optional} />
      {/snippet}
    </Field>
    <label class="flex min-h-11 items-center justify-between gap-3 font-medium">
      {t.connectors.on}<Switch bind:checked={on} />
    </label>
    {#if connector}
      <RemoveButton
        class="h-10 self-start px-4.5 max-mid:h-11"
        label={t.connectors.remove}
        title={t.connectors.removeTitle(connector.name)}
        text={t.connectors.removeText}
        onremove={() => void remove(connector.id)}
      />
    {/if}
  </div>
</Dialog>
