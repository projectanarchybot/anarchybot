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
  import FilePick from '../ui/FilePick.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import { kept } from './kept.svelte'
  import WhoUses from './WhoUses.svelte'

  /** Without one, sends a new file; with one, only who may use it changes. */
  type Props = { one?: Certificate; onclose: () => void }
  let { one, onclose }: Props = $props()

  /** As the server takes it, so that a file far beyond is not even sent. */
  const LARGEST = 64 * 1024

  const nameId = $props.id()
  const app = useApp()
  const asking = new Asking()
  let file = $state.raw<File>()
  /** Lives only while the dialog is open. */
  let password = $state('')
  let agentIds = $state.raw(untrack(() => one?.agentIds ?? []))
  /** `noFile` is found here: nothing is sent without one. */
  let problem = $state<DigitalCertificateProblem | 'noFile'>()
  let chooser: HTMLElement | undefined

  /** Said under the field it is about. */
  const ofPassword = $derived(problem === 'wrongPassword' ? t.sites.certificate.problems[problem] : undefined)
  const ofFile = $derived.by(() => {
    if (problem === 'noFile') return t.sites.certificate.noFile
    return problem && problem !== 'wrongPassword' ? t.sites.certificate.problems[problem] : undefined
  })

  async function save() {
    if (!one && !file) {
      problem = 'noFile'
      chooser?.focus()
      return
    }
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
          <div class="flex items-center gap-3">
            <!-- Named by what it says and then by the field, and described by the file chosen. -->
            <FilePick
              id={field.id}
              class="h-11 px-4.5"
              label={file ? t.sites.certificate.changeFile : t.flows.chooseFile}
              accept=".pfx,.p12,application/x-pkcs12"
              aria-labelledby="{field.id} {field.id}-label"
              aria-describedby={[file && nameId, field['aria-describedby']].filter(Boolean).join(' ') || undefined}
              onpicked={(picked) => {
                file = picked
                problem = undefined
              }}
              {@attach (button: HTMLElement) => void (chooser = button)}
            />
            {#if file}<span class="min-w-0 truncate text-muted" id={nameId}>{file.name}</span>{/if}
          </div>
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
