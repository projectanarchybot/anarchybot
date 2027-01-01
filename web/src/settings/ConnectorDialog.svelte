<script lang="ts">
  import { computerSaid, programElsewhere } from '../lib/computer'
  import { onDestroy, untrack } from 'svelte'
  import ConnectorUseField from '../care/ConnectorUseField.svelte'
  import { connectorLink, type Linked } from '../ties/connectorLink'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { Refusal, type Connector, type ReadyService, type SettingsQuestion, type WhyNot } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Command from '../ui/Command.svelte'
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
  const computer = $derived(computerSaid(app.workspace))
  const words = $derived(t.connectors.keyed)
  /** A service read by its key is changed where it was described. */
  const keyed = untrack(() => connector?.byKey !== undefined)

  let name = $state(untrack(() => connector?.name ?? suggested?.name ?? ''))
  let address = $state(untrack(() => connector?.address ?? suggested?.address ?? ''))
  let key = $state('')
  let on = $state(untrack(() => connector?.on ?? true))

  /** A program of the computer of the server: what runs it, and the command the yes was given to. */
  const written = untrack(() => connector?.command)
  let command = $state(written ?? '')
  let agreedTo = $state(written)
  /** Written only by the owner, who sees everything, at the computer it runs on. */
  const mayWrite = $derived(app.owns && app.advanced && app.settings?.programs === 'here')
  /** Why the program cannot be written where the person is, when they are who could elsewhere. */
  const elsewhere = $derived(app.owns && app.advanced && app.settings?.programs !== 'here' ? app.settings?.programs : undefined)
  const whyNot = $derived(elsewhere && programElsewhere(elsewhere, computer.in))

  let way = $state<'tools' | 'look' | 'program'>(untrack(() => written !== undefined) ? 'program' : keyed || untrack(() => pick) ? 'look' : 'tools')
  let form = $state.raw<KeyedForm>()
  /** Addresses, keys and commands of one's own are of the advanced mode; a ready service is of all. */
  const plain = $derived(!app.advanced && !form?.service)
  let ready = $state.raw<ReadyService[]>()
  let asking = $state.raw(new Asking())
  let last = $state<string>()
  let unread = $state<string>()

  /** Why one that did not connect did not, once the server has looked. */
  let explained = $state<WhyNot>()
  // Without an answer, the dialog is what it was.
  const explain = (id: string, typed?: string) => void app.ask({ type: 'whyNotConnected', id, address: typed }).then((found) => (explained = found), () => {})
  untrack(() => {
    if (connector?.error) explain(connector.id)
  })

  /** One that nothing answered is not kept, so the reason is asked of what was typed. */
  function refused(error: unknown): void {
    if (way !== 'tools' || !(error instanceof Refusal) || error.reason !== 'offline') return
    explain(connector?.id ?? newId(), address.trim())
  }

  /** What was made of a pasted link that carries its settings. */
  let linked = $state<'filled' | 'refused'>()

  function read(written: string): void {
    const link: Linked | undefined = connectorLink(written)
    if (link === undefined) {
      linked = undefined
    } else if (link === 'refused') {
      linked = 'refused'
      address = ''
    } else {
      linked = 'filled'
      address = link.address
      if (name.trim() === '') name = link.name
    }
  }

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

  function choose(next: typeof way): void {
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
    if (way === 'program') {
      const program = { type: 'putConnector' as const, id: connector?.id ?? newId(), name: name.trim(), address: '', on }
      // Elsewhere the command stays as it was, and the rest is changed.
      return mayWrite ? { ...program, command: command.trim(), agreed: true } : program
    }
    if (address.trim() === '') return
    explained = undefined
    return { type: 'putConnector', id: connector?.id ?? newId(), name: name.trim(), address: address.trim(), key: key || undefined, on }
  }

  const title = $derived.by(() => {
    if (connector) return t.connectors.change
    if (!form) return t.connectors.add
    return form.service?.name ?? words.other
  })
  const submitLabel = $derived.by(() => {
    if (picking || (way === 'program' && mayWrite && (command.trim() === '' || agreedTo !== command))) return null
    if (!form) return undefined
    if (form.testing || (asking.busy && form.looked)) return words.testing
    return form.failure && form.failure !== 'refused' ? words.retry : undefined
  })
</script>

{#snippet lead()}
  {#if unread}<Alert>{unread}</Alert>{/if}
  {#if explained}
    <p class={['text-13', explained === 'working' ? 'text-muted' : 'text-red-ink']} role="status">{t.ties.why[explained]}</p>
  {/if}
  {#if !connector && !form}
    <Segmented
      label={words.kind}
      fill
      tight={mayWrite}
      options={[
        { value: 'tools', label: words.tools },
        { value: 'look', label: words.look },
        ...(mayWrite ? [{ value: 'program' as const, label: t.connectors.program.kind }] : []),
      ]}
      bind:value={() => way, choose}
    />
    {#if whyNot}<p class="text-13 text-muted">{whyNot}</p>{/if}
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
  onrefused={refused}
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
  {#if form && !plain}
    <KeyedFields {form} />
  {:else if picking}
    <ServicePicker {ready} {last} onpick={(service) => (form = new KeyedForm(connectors(), service))} />
  {:else if keyed && !form}
    <div class="flex justify-center text-muted"><Spinner label={words.loading} /></div>
  {:else}
    {#if plain}
      <!-- What is set up already keeps working: its name, whether it is on, and removing it. -->
    {:else if way !== 'program'}
      <Field label={t.connectors.address}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" type="url" autocomplete="off" required placeholder="https://" {...field} bind:value={address} oninput={(event) => !connector && read(event.currentTarget.value)} />
        {/snippet}
      </Field>
      {#if linked}<p class={['text-13', linked === 'filled' ? 'text-muted' : 'text-red-ink']} role="status">{t.ties.link[linked]}</p>{/if}
      <Field label={t.connectors.key}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={key} placeholder={connector ? t.keepEmpty : t.connectors.optional} />
        {/snippet}
      </Field>
    {:else if mayWrite}
      <Field label={t.connectors.program.command}>
        {#snippet children(field)}
          <input class="control h-12 font-mono max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" required maxlength="2000" placeholder={t.connectors.program.example} {...field} bind:value={command} />
        {/snippet}
      </Field>
      {#if command.trim() !== ''}
        <CheckRow name={t.connectors.program.yes} detail={command} bind:checked={() => agreedTo === command, (yes) => (agreedTo = yes ? command : undefined)} />
      {/if}
    {:else}
      <Command {command} />
      {#if whyNot}<p class="text-13 text-muted">{whyNot}</p>{/if}
    {/if}
    <label class="flex min-h-11 items-center justify-between gap-3 font-medium">
      {t.connectors.on}<Switch bind:checked={on} />
    </label>
  {/if}
  {#if connector}<ConnectorUseField id={connector.id} />{/if}
</ItemDialog>
