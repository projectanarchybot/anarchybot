<script lang="ts">
  import { Proof } from '../anywhere/proof.svelte'
  import ProofNote from '../anywhere/ProofNote.svelte'
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Settings } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Switch from '../ui/Switch.svelte'

  type Props = { terminal: Settings['terminal'] }
  let { terminal }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  const id = $props.id()

  /** Away from the computer, turning it on waits for a yes of the person. */
  let confirming = $state(false)
  const proof = new Proof(app)

  function confirm() {
    if (proof.byAccount) void asking.run(() => proof.go({ type: 'setTerminal', on: true }))
  }

  async function change(on: boolean) {
    const done = await asking.run(() => app.change({ type: 'setTerminal', on }))
    if (done) confirming = false
  }

  /** The switch ends where the server says, whatever the press showed meanwhile. */
  function toggle(event: MouseEvent & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget
    asking.failure = undefined
    if (input.checked && terminal.needsCode) {
      // Not moved before the person confirms.
      event.preventDefault()
      confirming = true
    } else void change(input.checked).then(() => (input.checked = terminal.on))
  }
</script>

<div class="flex items-center gap-3">
  <label class="min-w-0 flex-1" for={id}>
    <span class="block font-medium">{t.terminal.setting}</span>
    <span class="block text-13 text-muted">{t.terminal.settingNote(computer.in)}</span>
  </label>
  <Switch {id} checked={terminal.on} onclick={toggle} />
</div>
{#if asking.failure && !confirming}<Alert>{asking.failure}</Alert>{/if}

{#if confirming}
  <Dialog
    title={t.terminal.setting}
    submitLabel={proof.byAccount ? t.places.prove : undefined}
    busy={asking.busy || proof.offline}
    onclose={() => {
      proof.stop()
      confirming = false
    }}
    onsubmit={confirm}
  >
    <div class="flex flex-col gap-3">
      <ProofNote {proof} />
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    </div>
  </Dialog>
{/if}
