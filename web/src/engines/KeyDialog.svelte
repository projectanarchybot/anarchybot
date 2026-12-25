<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { CliEngine, EngineInfo } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { toolNames } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { engines: EngineInfo[]; onclose: () => void }
  let { engines, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()

  let engine = $state<CliEngine>(untrack(() => engines.find((one) => !one.account)?.engine ?? 'claude'))
  /** Lives only while the dialog is open. */
  let key = $state('')
  const current = $derived(engines.find((one) => one.engine === engine))

  async function set(next?: string) {
    if (await asking.run(() => app.change({ type: 'setKey', engine, key: next }))) onclose()
  }
</script>

<Dialog
  title={t.models.apiKey}
  submitLabel={t.models.saveKey}
  busy={asking.busy}
  {onclose}
  onsubmit={() => key.trim() !== '' && void set(key.trim())}
>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Segmented
      label={t.form.engine}
      fill
      options={engines.map((one) => ({ value: one.engine, label: toolNames[one.engine] }))}
      bind:value={engine}
    >
      {#snippet lead(engine)}<BrandMark src={markOf(engine)} size={18} />{/snippet}
    </Segmented>
    <Field label={t.models.keyOf(toolNames[engine])}>
      {#snippet children(field)}
        <SecretInput {field} bind:value={key} />
      {/snippet}
    </Field>
    {#if current?.account === 'key'}
      <div class="flex items-center justify-between gap-3">
        <p class="text-13 text-muted">{t.models.keyEnding(current.keyEnd ?? '')}</p>
        <RemoveButton label={t.models.removeKey} title={t.models.removeKeyTitle} text={t.models.removeKeyText(computer.of)} onremove={() => void set()} />
      </div>
    {/if}
  </div>
</Dialog>
