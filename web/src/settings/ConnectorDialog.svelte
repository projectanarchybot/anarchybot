<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import ConnectorUseField from '../care/ConnectorUseField.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Connector, ReadyService, SettingsQuestion } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import SecretInput from '../ui/SecretInput.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Switch from '../ui/Switch.svelte'
  import ItemDialog from './ItemDialog.svelte'
  import KeyedFields from './KeyedFields.svelte'
  import { KeyedForm } from './keyed.svelte'
  import ServicePicker from './ServicePicker.svelte'

  /** Without a connector, adds one. */
  type Props = {
    connector?: Connector
    /** The key of a ready service to add, whose form opens at once. */
    pick?: string
    /** Where the one to add is and what to call it, already written. */
    suggested?: { name: string; address: string }
    onclose: () => void
  }
  let { connector, pick, suggested, onclose }: Props = $props()

  const app = useApp()
  const words = $derived(t.connectors.keyed)
  /** A service read by its key is changed where it was described. */
  const keyed = untrack(() => connector?.byKey !== undefined)

  let name = $state(untrack(() => connector?.name ?? suggested?.name ?? ''))
  let address = $state(untrack(() => connector?.address ?? suggested?.address ?? ''))
  let key = $state('')
  let on = $state(untrack(() => connector?.on ?? true))

  let way = $state<'tools' | 'look'>(keyed || untrack(() => pick) ? 'look' : 'tools')
  let form = $state.raw<KeyedForm>()
  let ready = $state.raw<ReadyService[]>()
  let asking = $state.raw(new Asking())
  let last = $state<string>()
  let unread = $state<string>()

  const looking = $derived(way === 'look')
  const picking = $derived(looking && !keyed && !form)
  const connectors = () => app.settings?.connectors ?? []

  async function readReady(): Promise<void> {
    if (ready) return
    try {
      ready = await app.ask({ type: 'readyServices' })
    } catch (error) {
      unread = why(error)
      ready = []
    }
    if (keyed && !form) form = new KeyedForm(connectors(), ready.find((one) => one.address === connector!.address), connector)
    const picked = ready.find((one) => one.key === pick)
    if (picked && !form) form = new KeyedForm(connectors(), picked)
  }

  if (keyed || untrack(() => pick)) void readReady()
  onDestroy(() => form?.leave())

  function choose(next: 'tools' | 'look'): void {
    way = next
    if (next === 'look') void readReady()
  }

  function back(): void {
    last = form?.service?.key ?? ''
    form?.leave()
    form = undefined
    asking = new Asking()
  }

  function save(): SettingsQuestion | undefined | Promise<SettingsQuestion | undefined> {
    if (looking) return form?.save(app)
    if (address.trim() === '') return
    return { type: 'putConnector', id: connector?.id ?? newId(), name: name.trim(), address: address.trim(), key: key || undefined, on }
  }

  const title = $derived.by(() => {
    if (connector) return t.connectors.change
    if (!form) return t.connectors.add
    return form.service?.name ?? words.other
  })
  const submitLabel = $derived.by(() => {
    if (picking) return null
    if (!form) return undefined
    if (form.testing || (asking.busy && form.looked)) return words.testing
    return form.failure && form.failure !== 'refused' ? words.retry : undefined
  })
</script>

{#snippet lead()}
  {#if unread}<Alert>{unread}</Alert>{/if}
  {#if !connector && !form}
    <Segmented
      label={words.kind}
      fill
      options={[
        { value: 'tools', label: words.tools },
        { value: 'look', label: words.look },
      ]}
      bind:value={() => way, choose}
    />
  {/if}
  {#if form?.failure && form.failure !== 'refused'}
    <p class="flex items-start gap-2 text-13 text-red-ink" role="alert">
      <Icon name={more.triangleAlert} size={16} /><span class="min-w-0">{words.nothing[form.failure](form.who)}</span>
    </p>
  {/if}
{/snippet}

<ItemDialog
  {title}
  bind:name={
    () => (form ? form.name : name),
    (value) => {
      if (form) form.name = value
      else name = value
    }
  }
  named={!looking || (form !== undefined && (form.connector !== undefined || form.service === undefined))}
  focusName={looking && form !== undefined && !form.service && !form.connector}
  {save}
  {lead}
  {submitLabel}
  dimmed={looking}
  onback={form && !connector ? back : undefined}
  {asking}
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
  {#if form}
    <KeyedFields {form} />
  {:else if picking}
    <ServicePicker {ready} {last} onpick={(service) => (form = new KeyedForm(connectors(), service))} />
  {:else if keyed}
    <div class="flex justify-center text-muted"><Spinner label={words.loading} /></div>
  {:else}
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
  {/if}
  {#if connector}<ConnectorUseField id={connector.id} />{/if}
</ItemDialog>
