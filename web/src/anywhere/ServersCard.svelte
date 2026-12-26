<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { KeptServer, Question } from '../lib/protocol'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import LockNote from '../ui/LockNote.svelte'
  import { more } from '../ui/moreIcons'
  import NameDialog from '../ui/NameDialog.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import Tag from '../ui/Tag.svelte'
  import PlaceRow from './PlaceRow.svelte'
  import ServerForm from './ServerForm.svelte'

  /** The servers the person goes between. This one is the address it is being seen by. */
  const app = useApp()
  const changing = new Asking()

  let kept = $state.raw<KeptServer[]>([])
  let adding = $state(false)
  let renaming = $state.raw<KeptServer>()

  // With an account, the other servers of the person are listed on its site, and none is typed here.
  const rev = $derived(app.workspace?.anywhere?.rev)
  let site = $state<string>()
  $effect(() => {
    if (rev === undefined) return
    untrack(() => void app.ask({ type: 'places' }).then((places) => (site = places.account?.site), () => {}))
  })

  const load = () => app.ask({ type: 'keptServers' }).then((told) => (kept = told))
  void changing.run(load)

  const here = $derived(kept.find((one) => new URL(one.address).origin === location.origin))
  const others = $derived(kept.filter((one) => one !== here))
  const shown = (address: string) => address.slice(address.indexOf('://') + 3)

  function change(command: Extract<Question, { type: 'keepServer' | 'forgetServer' }>) {
    void changing.inTurn(command, async () => {
      await app.ask(command)
      await load()
    })
  }

  function rename(server: KeptServer, name: string) {
    renaming = undefined
    change({ type: 'keepServer', ...server, name })
  }

  const menu = (server: KeptServer) => [
    { name: t.folders.rename, chosen: () => (renaming = server) },
    { name: t.remove, chosen: () => change({ type: 'forgetServer', id: server.id }) },
  ]
</script>

{#snippet tile()}<IconTile icon={more.server} tone="orange" />{/snippet}

{#snippet options(server: KeptServer)}
  <RowMenu label={t.servers.options(server.name)} size={44} items={menu(server)} />
{/snippet}

<SettingsCard group="servidores">
  {#snippet action()}
    {#if rev === undefined}
      <IconButton icon="plus" label={t.servers.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (adding = true)} />
    {/if}
  {/snippet}
  {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
  <ul class="flex flex-col gap-3">
    <PlaceRow title={here?.name ?? app.workspace?.serverName ?? t.servers.thisOne} detail={location.host}>
      {#snippet start()}{@render tile()}{/snippet}
      {#snippet end()}
        <span class="flex items-center gap-1">
          <Tag tone="green">{t.servers.here}</Tag>
          {#if here}{@render options(here)}{/if}
        </span>
      {/snippet}
    </PlaceRow>
    {#each others as server (server.id)}
      <PlaceRow title={server.name} detail={shown(server.address)}>
        {#snippet start()}{@render tile()}{/snippet}
        {#snippet end()}
          <span class="flex items-center">
            <Button class="h-11 px-4" onclick={() => location.assign(server.address)}>{t.servers.open}</Button>
            {@render options(server)}
          </span>
        {/snippet}
      </PlaceRow>
    {/each}
  </ul>
  {#if others.length > 0}
    <LockNote text={t.servers.apart} />
  {/if}
  {#if rev !== undefined}
    <p class="text-13 text-muted">{t.servers.ofAccount}</p>
    {#if site}
      <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => location.assign(site ?? '')}>{t.door.site}</Button>
    {/if}
  {:else if others.length === 0}
    <p class="text-13 text-muted">{t.servers.alone}</p>
  {/if}
</SettingsCard>

{#if adding}
  <ServerForm
    onclose={() => (adding = false)}
    onkept={() => {
      adding = false
      void changing.inTurn('kept', load)
    }}
  />
{/if}
{#if renaming}
  {const server = $derived(renaming)}
  <NameDialog title={t.folders.rename} name={server.name} onclose={() => (renaming = undefined)} onsave={(name) => rename(server, name)} />
{/if}
