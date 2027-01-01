<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Linked, Team, Workspace } from '../lib/protocol'
  import { conversationHref, newId } from '../lib/route'
  import TextField from '../sites/TextField.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { workspace: Workspace; team: Team }
  let { workspace, team }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  asking.run(() => app.change({ type: 'settings' }))
  const connectors = $derived(app.settings?.connectors ?? [])

  /** Typing an address and a key is of the advanced mode: without it, only what is there is linked. */
  const ways = $derived(
    (['app', 'key', 'file'] as const)
      .filter((value) => app.advanced || (value === 'app' ? connectors.length > 0 : value === 'file'))
      .map((value) => ({ value, label: t.teams.ways[value] })),
  )
  let picked = $state<Linked>('app')
  const way = $derived(ways.some((one) => one.value === picked) ? picked : 'file')
  /** Empty while the person is adding one that is not linked yet. */
  let picking = $state('')
  const chosen = $derived(picking || (app.advanced ? '' : (connectors[0]?.id ?? '')))
  let name = $state('')
  let address = $state('')
  /** Lives only while the dialog is open. */
  let key = $state('')

  const adding = $derived(way === 'key' || (way === 'app' && chosen === ''))
  const close = () => (app.linking = undefined)

  async function link() {
    const { conversationId } = team
    const done = await asking.run(async () => {
      let connector: string | undefined
      if (way === 'app') {
        connector = chosen || newId()
        if (!chosen) await app.change({ type: 'putConnector', id: connector, name: name.trim(), address: address.trim(), key: key || undefined, on: true })
      }
      if (way === 'key') {
        const agentIds = workspace.conversations.find((one) => one.id === conversationId)?.agentIds ?? []
        await app.change({ type: 'putSecret', id: newId(), name: name.trim(), value: key, agentIds })
      }
      await app.ask({ type: 'linkTeam', conversationId, linked: way, app: connector ?? null })
      return true
    })
    if (!done) return
    // The address is no secret, and saying it is how the bots of the team come to know it.
    if (way === 'key') app.say(conversationId, t.teams.keyLine(name.trim(), address.trim()))
    // A file goes by the box of the conversation, where any other is attached.
    if (way === 'file') location.hash = conversationHref(conversationId)
    close()
  }
</script>

<Dialog title={t.teams.linkTitle} submitLabel={t.teams.link} busy={asking.busy} onclose={close} onsubmit={link} width={440}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Segmented label={t.teams.linkWay} options={ways} bind:value={() => way, (value) => (picked = value)} fill />
    {#if way === 'app' && connectors.length > 0}
      <Field label={t.teams.which}>
        {#snippet children(field)}
          <select class="control h-12 max-mid:text-16" {...field} bind:value={() => chosen, (value) => (picking = value)}>
            {#if app.advanced}<option value="">{t.teams.another}</option>{/if}
            {#each connectors as connector (connector.id)}<option value={connector.id}>{connector.name}</option>{/each}
          </select>
        {/snippet}
      </Field>
    {/if}
    {#if adding}
      <TextField label={t.teams.systemName} bind:value={name} required />
      <Field label={t.teams.address}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" type="url" pattern="https://.+" autocomplete="off" required placeholder="https://" {...field} bind:value={address} />
        {/snippet}
      </Field>
      <Field label={t.teams.key}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={key} required={way === 'key'} />
        {/snippet}
      </Field>
    {/if}
    <p class="text-13 text-muted">{way === 'file' ? t.teams.fileNote : way === 'key' ? t.teams.keyNote : t.teams.readsNote}</p>
  </div>
</Dialog>
