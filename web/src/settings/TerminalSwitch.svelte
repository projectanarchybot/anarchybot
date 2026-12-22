<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Settings } from '../lib/protocol'
  import { CODE_DIGITS, codeDigits } from '../lib/session'
  import { words } from '../lib/words/panels'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Switch from '../ui/Switch.svelte'

  type Props = { terminal: Settings['terminal'] }
  let { terminal }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const id = $props.id()

  /** Away from the computer, turning it on waits for the code. */
  let confirming = $state(false)
  let code = $state('')

  async function change(on: boolean, proof?: string) {
    const done = await asking.run(() => app.change({ type: 'setTerminal', on, ...(proof !== undefined && { code: proof }) }))
    if (done) confirming = false
  }

  /** The switch ends where the server says, whatever the press showed meanwhile. */
  function toggle(event: MouseEvent & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget
    asking.failure = undefined
    code = ''
    if (input.checked && terminal.needsCode) {
      // Not moved before the code is typed.
      event.preventDefault()
      confirming = true
    } else void change(input.checked).then(() => (input.checked = terminal.on))
  }
</script>

<div class="flex items-center gap-3">
  <label class="min-w-0 flex-1" for={id}>
    <span class="block font-medium">{words.terminal.setting}</span>
    <span class="block text-13 text-muted">{words.terminal.settingNote}</span>
  </label>
  <Switch {id} checked={terminal.on} onclick={toggle} />
</div>
{#if asking.failure && !confirming}<Alert>{asking.failure}</Alert>{/if}

{#if confirming}
  <Dialog
    title={words.terminal.setting}
    submitLabel={words.terminal.confirm}
    busy={asking.busy}
    onclose={() => (confirming = false)}
    onsubmit={() => code.length === CODE_DIGITS && void change(true, code)}
  >
    <div class="flex flex-col gap-3">
      <p class="text-muted">{words.terminal.askCode}</p>
      <Field label={words.terminal.code}>
        {#snippet children(field)}
          <input
            class="control h-12 max-mid:text-16"
            inputmode="numeric"
            autocomplete="one-time-code"
            required
            {...field}
            bind:value={() => code, (typed) => (code = codeDigits(typed))}
          />
        {/snippet}
      </Field>
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    </div>
  </Dialog>
{/if}
