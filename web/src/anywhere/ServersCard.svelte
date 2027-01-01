<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { seenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AccountServer, AccountServers, KeptServer, Question } from '../lib/protocol'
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
  import InviteDialog from './InviteDialog.svelte'
  import MoveDialog from './MoveDialog.svelte'
  import MoveStatus from './MoveStatus.svelte'
  import PlaceRow from './PlaceRow.svelte'

  /** The servers the person goes between. This one is the address it is being seen by. */
  const app = useApp()
  const changing = new Asking()

  let kept = $state.raw<KeptServer[]>([])
  let renaming = $state.raw<KeptServer>()

  // The other servers of the person are listed on the site of the account, and none is typed here.
  const rev = $derived(app.workspace?.anywhere?.rev)
  let site = $state<string>()
  $effect(() => {
    if (rev === undefined) return
    untrack(() => void app.ask({ type: 'places' }).then((places) => (site = places.account?.site), () => {}))
  })

  // Only the owner of the server moves it or puts the program on another.
  let account = $state.raw<AccountServers>()
  let dialog = $state<'move' | 'invite'>()

  const load = () => app.ask({ type: 'keptServers' }).then((told) => (kept = told))
  const lookAround = () => app.ask({ type: 'accountServers' }).then((told) => (account = told))
  void changing.run(() => Promise.all([load(), app.owns && lookAround()]))

  const move = $derived(account?.moving)
  const underWay = $derived(move?.phase === 'sending' || move?.phase === 'starting')
  $effect(() => {
    if (!underWay) return
    // A look that fails is only a look: the next one says how it stands.
    const timer = setInterval(() => void lookAround().catch(() => {}), 2000)
    return () => clearInterval(timer)
  })
  const online = $derived(account?.servers.filter((server) => server.online) ?? [])
  const moveBack = () => void changing.inTurn('moveBack', async () => (account = await app.ask({ type: 'moveBack' })))

  const here = $derived(kept.find((one) => new URL(one.address).origin === location.origin))
  // One the account already lists is not shown twice.
  const listed = $derived(new Set(account?.servers.map((server) => server.address)))
  const others = $derived(kept.filter((one) => one !== here && !listed.has(new URL(one.address).origin)))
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

  const told = (server: AccountServer) => {
    if (!server.online) return t.servers.awaySince(seenAt(server.seenAt, Date.now()))
    return [shown(server.address), server.version && t.servers.version(server.version)].filter(Boolean).join(' · ')
  }
  const targetAddress = $derived(account?.servers.find((server) => server.name === move?.name)?.address)

  const menu = (server: KeptServer) => [
    { name: t.folders.rename, chosen: () => (renaming = server) },
    { name: t.remove, chosen: () => change({ type: 'forgetServer', id: server.id }) },
  ]
</script>

{#snippet tile()}<IconTile icon={more.server} tone="orange" />{/snippet}

{#snippet options(server: KeptServer)}
  <RowMenu label={t.servers.options(server.name)} size={44} items={menu(server)} />
{/snippet}

{#snippet add()}
  {#if account?.listed}
    <IconButton icon="plus" label={t.servers.add} look="field" size={44} onclick={() => (dialog = 'invite')} />
  {/if}
{/snippet}

<SettingsCard group="servidores" action={add}>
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
    {#each account?.servers ?? [] as server (server.name)}
      <PlaceRow title={server.label} detail={told(server)}>
        {#snippet start()}{@render tile()}{/snippet}
        {#snippet end()}
          {#if server.online}
            <span class="flex items-center gap-1">
              <Tag tone="green">{t.places.on}</Tag>
              <Button class="h-11 px-4" onclick={() => location.assign(server.address)}>{t.servers.open}</Button>
            </span>
          {/if}
        {/snippet}
      </PlaceRow>
    {/each}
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
  {#if others.length > 0 || listed.size > 0}
    <LockNote text={t.servers.apart} />
  {/if}
  {#if move}
    <MoveStatus {move} address={targetAddress} busy={changing.busy} onback={moveBack} onretry={() => (dialog = 'move')} />
  {:else if listed.size > 0}
    <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => (dialog = 'move')}>{t.servers.move}</Button>
  {/if}
  {#if !account?.listed}
    <p class="text-13 text-muted">{t.servers.ofAccount}</p>
  {/if}
  {#if site && !account?.listed}
    <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => location.assign(site ?? '')}>{t.door.site}</Button>
  {/if}
</SettingsCard>

{#if renaming}
  {const server = $derived(renaming)}
  <NameDialog title={t.folders.rename} name={server.name} onclose={() => (renaming = undefined)} onsave={(name) => rename(server, name)} />
{/if}

{#if dialog === 'invite'}
  <InviteDialog onclose={() => (dialog = undefined)} />
{:else if dialog === 'move'}
  <MoveDialog here={here?.name ?? app.workspace?.serverName ?? t.servers.thisOne} servers={online} onclose={() => (dialog = undefined)} onmoving={(told) => (account = told)} />
{/if}
