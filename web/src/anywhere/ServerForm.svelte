<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { Refusal } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import NameField from '../ui/NameField.svelte'
  import Window from '../ui/Window.svelte'

  type Props = { onclose: () => void; onkept: () => void }
  let { onclose, onkept }: Props = $props()

  const app = useApp()
  let name = $state('')
  let address = $state('')
  let failure = $state<string>()
  let busy = $state(false)

  async function keep() {
    if (busy || !name.trim() || !address.trim()) return
    busy = true
    failure = undefined
    try {
      await app.ask({ type: 'keepServer', name, address })
      onkept()
    } catch (error) {
      failure = error instanceof Refusal && error.reason === 'invalid' ? t.servers.badAddress : why(error)
    }
    busy = false
  }
</script>

<Window title={t.servers.add} {onclose} onsubmit={() => void keep()}>
  <NameField bind:value={name} maxlength={40} />
  <Field label={t.servers.address}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" autocomplete="off" inputmode="url" autocapitalize="off" spellcheck="false" required {...field} bind:value={address} />
    {/snippet}
  </Field>
  <p class="text-13 text-muted">{t.servers.keeps}</p>
  {#if failure}<Alert>{failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" type="submit" aria-busy={busy}>{t.servers.keep}</Button>
  {/snippet}
</Window>
