<script lang="ts">
  import { untrack } from 'svelte'
  import ConnectorUseField from '../care/ConnectorUseField.svelte'
  import type { Connector, SettingsQuestion } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Switch from '../ui/Switch.svelte'
  import ItemDialog from './ItemDialog.svelte'

  /** Without a connector, adds one. */
  type Props = { connector?: Connector; onclose: () => void }
  let { connector, onclose }: Props = $props()

  let name = $state(untrack(() => connector?.name ?? ''))
  let address = $state(untrack(() => connector?.address ?? ''))
  let key = $state('')
  let on = $state(untrack(() => connector?.on ?? true))

  function save(): SettingsQuestion {
    return {
      type: 'putConnector',
      id: connector?.id ?? newId(),
      name: name.trim(),
      address: address.trim(),
      key: key || undefined,
      on,
    }
  }
</script>

<ItemDialog
  title={connector ? t.connectors.change : t.connectors.add}
  bind:name
  save={() => (address.trim() === '' ? undefined : save())}
  removal={connector && {
    label: t.connectors.remove,
    title: t.connectors.removeTitle(connector.name),
    text: t.connectors.removeText,
    question: { type: 'removeConnector', id: connector.id },
  }}
  leaving={connector?.signedIn && {
    label: t.connectors.leave,
    title: t.connectors.leaveTitle(connector.name),
    text: t.connectors.leaveText,
    question: { type: 'signOut', id: connector.id },
  }}
  {onclose}
>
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
  {#if connector}<ConnectorUseField id={connector.id} />{/if}
</ItemDialog>
