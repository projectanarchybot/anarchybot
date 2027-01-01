<script lang="ts">
  import { useLooked } from '../../care/looked.svelte'
  import { narrow, useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { t } from '../../lib/page-texts'
  import ServerNameField from '../../preparing/ServerNameField.svelte'
  import Button from '../../ui/Button.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import IconTile from '../../ui/IconTile.svelte'
  import { more } from '../../ui/moreIcons'
  import { marked } from '../finding.svelte'

  /** The server itself: its name, how it is and the way to name it anew. */
  const app = useApp()
  const looked = useLooked()
  const asking = new Asking()
  const words = $derived(t.preparing.server)
  const name = $derived(app.workspace?.serverName)
  const chosen = $derived(app.workspace?.serverNamed ?? false)
  const standing = $derived.by(() => {
    if (looked.checkup?.problems.length) return t.care.server.attention
    return narrow.current ? t.settingsPage.server.activeShort : t.settingsPage.server.active
  })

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

<section class="flex flex-none items-center gap-3.5 rounded-3xl max-mid:gap-3" aria-label={t.settingsPage.groups.nome} tabindex="-1" {@attach marked('nome')}>
  <IconTile icon={more.server} tone="orange" size={narrow.current ? 40 : 48} />
  <div class="flex min-w-0 flex-1 flex-col">
    <h2 class="truncate text-18 font-semibold max-mid:text-16">{name ?? words.unnamed}</h2>
    <p class="text-13 text-muted">{standing}</p>
  </div>
  <Button class="h-11 flex-none px-4" onclick={open}>{t.settingsPage.server.rename}</Button>
</section>

{#if draft !== undefined}
  <Dialog title={words.change} submitLabel={t.form.save} onclose={() => (draft = undefined)} onsubmit={() => void save()}>
    <ServerNameField bind:value={draft} computer={chosen ? undefined : name} failure={asking.failure} />
  </Dialog>
{/if}
