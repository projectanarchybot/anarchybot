<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { toBase64 } from '../lib/base64'
  import { t } from '../lib/page-texts'
  import type { Certificate, DigitalCertificateProblem } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import { kept } from './kept.svelte'
  import WhoUses from './WhoUses.svelte'

  /** Without one, sends a new file; with one, only who may use it changes. */
  type Props = { one?: Certificate; onclose: () => void }
  let { one, onclose }: Props = $props()

  /** As the server takes it, so that a file far beyond is not even sent. */
  const LARGEST = 64 * 1024

  const app = useApp()
  const asking = new Asking()
  let file = $state.raw<File>()
  /** Lives only while the dialog is open. */
  let password = $state('')
  let agentIds = $state.raw(untrack(() => one?.agentIds ?? []))
  let problem = $state<DigitalCertificateProblem>()

  /** Said under the field it is about. */
  const ofPassword = $derived(problem === 'wrongPassword' ? t.sites.certificate.problems[problem] : undefined)
  const ofFile = $derived(problem && problem !== 'wrongPassword' ? t.sites.certificate.problems[problem] : undefined)

  async function save() {
    problem = file && file.size > LARGEST ? 'tooBig' : undefined
    if (problem) return
    const done = await asking.run(async () => {
      const sent = file ? { file: toBase64(new Uint8Array(await file.arrayBuffer())), password } : {}
      await kept.change(app, { type: 'putCertificate', id: one?.id ?? newId(), agentIds, ...sent })
    })
    if (!done) return
    problem = kept.now?.certificateProblem
    if (!problem) onclose()
  }
</script>

<Dialog title={one ? t.sites.certificate.change : t.sites.certificate.title} submitLabel={t.sites.keepIt} width={420} busy={asking.busy} dimmed {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if !one}
      <Field label={t.sites.certificate.file} error={ofFile}>
        {#snippet children(field)}
          <input
            {...field}
            type="file"
            class="control h-12 py-2.5"
            accept=".pfx,.p12,application/x-pkcs12"
            required
            onchange={(event) => {
              file = event.currentTarget.files?.[0]
              problem = undefined
            }}
          />
        {/snippet}
      </Field>
      <Field label={t.sites.certificate.password} error={ofPassword}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={password} />
        {/snippet}
      </Field>
    {/if}
    <WhoUses bind:agentIds />
  </div>
</Dialog>
