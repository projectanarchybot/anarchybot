<script lang="ts">
  import { onMount } from 'svelte'
  import ProofNote from '../anywhere/ProofNote.svelte'
  import { Proof } from '../anywhere/proof.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import { CODE_DIGITS } from '../lib/session'
  import SwitchRow from '../settings/general/SwitchRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import CodeField from '../ui/CodeField.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'

  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  const proof = new Proof(app)
  const words = $derived(t.care.removing)
  /** The word the server takes: its name, or the one of the program for a server with none. */
  const name = $derived(app.workspace?.serverName ?? 'anarchy')
  // The same rule as of the terminal: from outside, the person says again that it is them.
  const needsProof = $derived(app.settings?.terminal.needsCode === true)

  let copy = $state(true)
  /** The copies already go somewhere, and so does the one from before removing. */
  let sends = $state(false)
  let typed = $state('')
  let code = $state('')
  let wrong = $state<string>()
  // Without an answer, the copy is offered as a download.
  onMount(() => void app.ask({ type: 'copies' }).then((copies) => (sends = copies.sends), () => {}))

  function remove() {
    if (typed.trim().toLowerCase() !== name.toLowerCase()) {
      wrong = words.wrongName
      return
    }
    wrong = undefined
    const command = { type: 'removeServer', name: typed.trim(), copy } as const
    if (needsProof && proof.byAccount) void asking.run(() => proof.go(command))
    else if (!needsProof || code.length === CODE_DIGITS) {
      // Answered once the copy is out, over which the screen of the removal shows meanwhile.
      void asking.run(async () => {
        await app.ask({ ...command, ...(needsProof && { code }) })
        onclose()
      })
    }
  }
</script>

<Dialog title={words.title(name)} width={420} submitLabel={words.go} danger busy={asking.busy || proof.offline} {onclose} onsubmit={remove}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <p class="text-15 leading-[22px]">{words.text}</p>
    <ul><SwitchRow strong title={words.copy} help={sends ? words.send : words.download} on={copy} set={(on) => (copy = on)} /></ul>
    <Field label={words.type(name)} error={wrong}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" required {...field} bind:value={typed} />
      {/snippet}
    </Field>
    {#if needsProof}
      {#if proof.byAccount}
        <ProofNote {proof} />
      {:else}
        <CodeField bind:code label={t.places.windowCode} />
        <p class="text-13 text-muted">{t.places.noWindow}</p>
      {/if}
    {/if}
  </div>
</Dialog>
