<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ProviderInfo, ServiceReport, SettingsQuestion } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import ItemDialog from './ItemDialog.svelte'

  /** Without a service, adds one. */
  type Props = { provider?: ProviderInfo; onclose: () => void }
  let { provider, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  const id = untrack(() => provider?.id) ?? newId()

  let name = $state(untrack(() => provider?.name ?? ''))
  let address = $state(untrack(() => provider?.address ?? ''))
  let key = $state('')
  let typed = $state(untrack(() => provider?.models.join('\n') ?? ''))
  let report = $state.raw<ServiceReport>()

  const models = $derived(
    typed
      .split('\n')
      .map((line) => line.trim())
      .filter((line) => line !== ''),
  )

  async function test() {
    report = undefined
    await asking.run(async () => {
      report = await app.ask({ type: 'testProvider', id: provider?.id, address: address.trim(), key: key || undefined })
      if (report.models.length > 0) typed = report.models.join('\n')
    })
  }

  function save(): SettingsQuestion | undefined {
    if (address.trim() === '' || models.length === 0) return undefined
    return { type: 'putProvider', id, name: name.trim(), address: address.trim(), key: key || undefined, models }
  }
</script>

<ItemDialog
  title={provider ? t.services.change : t.services.add}
  bind:name
  {save}
  removal={provider && {
    label: t.services.remove,
    title: t.services.removeTitle(provider.name),
    text: t.services.removeText,
    question: { type: 'removeProvider', id },
  }}
  {onclose}
>
  <!-- Without the advanced mode one that was there is only named and removed. -->
  {#if app.advanced}
  <Field label={t.services.address}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" type="url" autocomplete="off" required placeholder="http://localhost:11434/v1" {...field} bind:value={address} />
    {/snippet}
  </Field>
  <Field label={t.services.key}>
    {#snippet children(field)}
      <SecretInput {field} bind:value={key} placeholder={provider ? t.keepEmpty : t.services.optional} />
    {/snippet}
  </Field>
  <div class="flex items-center gap-3">
    <Button class="h-9 px-3.5 max-mid:h-11" aria-busy={asking.busy} onclick={() => void test()}>{t.services.test}</Button>
    <p class={['min-w-0 flex-1 text-13', report?.problem ? 'text-red-ink' : 'text-muted']} role="status">
      {report ? (report.problem === 'address' ? t.services.badAddress(computer.in) : report.problem ? t.services.problems[report.problem] : t.services.works(report.models.length)) : ''}
    </p>
  </div>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <Field label={t.services.models}>
    {#snippet children(field)}
      <textarea class="control min-h-24 py-3 max-mid:text-16" autocomplete="off" required placeholder={t.services.modelsHint} {...field} bind:value={typed}></textarea>
    {/snippet}
  </Field>
  {/if}
</ItemDialog>
