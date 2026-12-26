<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { t } from '../../lib/page-texts'
  import ServerNameField from '../../preparing/ServerNameField.svelte'
  import Button from '../../ui/Button.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import ItemRow from '../ItemRow.svelte'
  import SettingsCard from '../SettingsCard.svelte'

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.preparing.server)
  const name = $derived(app.workspace?.serverName)
  const chosen = $derived(app.workspace?.serverNamed ?? false)

  /** What is being typed, while the dialog is open. */
  let draft = $state<string>()

  function open() {
    asking.failure = undefined
    draft = chosen ? (name ?? '') : ''
  }

  async function save() {
    const typed = draft ?? ''
    if (await asking.run(() => app.ask({ type: 'setServerName', name: typed }))) draft = undefined
  }
</script>

<SettingsCard group="nome">
  <ul>
    <ItemRow title={t.form.name} detail={name ?? words.unnamed} wrap>
      {#snippet end()}<Button class="h-11 px-4" aria-label={words.change} onclick={open}>{t.tight.change}</Button>{/snippet}
    </ItemRow>
  </ul>
</SettingsCard>

{#if draft !== undefined}
  <Dialog title={words.change} submitLabel={t.form.save} onclose={() => (draft = undefined)} onsubmit={() => void save()}>
    <ServerNameField bind:value={draft} computer={chosen ? undefined : name} failure={asking.failure} />
  </Dialog>
{/if}
