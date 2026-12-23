<script lang="ts">
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { t } from '../lib/page-texts'
  import type { AgentColor } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import NoBot from '../ui/NoBot.svelte'
  import type { ServerState } from './server.svelte'
  import Step from './Step.svelte'

  type Props = { server: ServerState }
  let { server }: Props = $props()

  const words = $derived(t.preparing.done)
  const places = $derived(server.places)

  type Address = { icon: IconSource; tone: AgentColor; title: string; address: string; url: string }

  /** Where the server is reached from, of what is on. */
  const addresses = $derived.by((): Address[] => {
    if (!places) return []
    const { local, network, private: tailnet, own } = places
    return [
      { icon: more.monitor, tone: 'green' as const, title: t.places.here, address: local, url: `http://${local}` },
      ...(network?.on && network.address ? [{ icon: 'wifi' as const, tone: 'blue' as const, title: t.places.house, address: network.address, url: `http://${network.address}` }] : []),
      ...(tailnet.on && tailnet.name ? [{ icon: more.smartphone, tone: 'violet' as const, title: t.preparing.places.anywhere, address: tailnet.name, url: `https://${tailnet.name}` }] : []),
      ...(own ? [{ icon: 'globe' as const, tone: 'orange' as const, title: t.places.own, address: own, url: `https://${own}` }] : []),
    ]
  })
</script>

<Step
  {server}
  step={5}
  title={words.title}
  note={words.note}
  next={{ label: words.make, run: () => void server.go(6) }}
>
  <NoBot bare />
  <ul class="flex flex-col gap-3">
    {#each addresses as one (one.url)}
      <PlaceRow tall title={one.title} detail={one.address}>
        {#snippet start()}<IconTile icon={one.icon} tone={one.tone} />{/snippet}
        {#snippet end()}<CopyButton text={one.url} label={t.places.copyAddress} size={44} />{/snippet}
      </PlaceRow>
    {/each}
  </ul>
  {#snippet end()}
    <Button look="quiet" class="h-12 px-4" onclick={() => void server.moving.run(() => server.app.ask({ type: 'botLater' }))}>{words.enter}</Button>
  {/snippet}
</Step>
