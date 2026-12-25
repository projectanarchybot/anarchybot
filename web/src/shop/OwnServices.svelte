<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Connector } from '../lib/protocol'
  import ConnectorDialog from '../settings/ConnectorDialog.svelte'
  import ItemRow from '../settings/ItemRow.svelte'
  import SignInDialog from '../settings/SignInDialog.svelte'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Switch from '../ui/Switch.svelte'
  import { s } from './words'

  /** What the person added by hand: turned on and off, signed in, changed and removed. */
  type Props = { connectors: Connector[] }
  let { connectors }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let editing = $state.raw<Connector>()
  let signingIn = $state<string>()
  // It goes away by itself once the connector no longer asks.
  const signing = $derived(connectors.find((one) => one.id === signingIn && waits(one)))

  const waits = ({ error }: Connector): boolean => error === 'signIn' || error === 'signInAgain'

  /** A key that stopped is put right by typing another. */
  const swaps = ({ byKey, error }: Connector): boolean => byKey !== undefined && error === 'refused'

  function detail(connector: Connector): string {
    const { error, tools, byKey } = connector
    if (swaps(connector)) return t.connectors.keyed.keyRefused
    if (error) return t.connectors.errors[error]
    if (byKey) return t.connectors.keyed.only(byKey.reads.length)
    return tools === undefined ? '' : t.connectors.tools(tools)
  }

  const turn = ({ id, name, address }: Connector, on: boolean) =>
    void asking.inTurn([id, on], () => app.change({ type: 'putConnector', id, name, address, on }))
</script>

<section class="flex flex-col gap-3 rounded-[22px] border border-line bg-card p-4.5" aria-label={s.own}>
  <h2 class="text-16 font-semibold">{s.own}</h2>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    {#each connectors as connector (connector.id)}
      <ItemRow title={connector.name} detail={detail(connector)} wrong={connector.error !== undefined && !waits(connector)} onopen={app.owns ? () => (editing = connector) : undefined}>
        {#snippet start()}
          <BrandMark src={connector.icon ? `/connectors/${connector.id}/icon` : markAt(connector.address)} other={{ icon: 'plug', tone: 'green' }} lazy />
        {/snippet}
        {#snippet end()}
          {#if !app.owns}
            <span class="text-13 text-muted">{connector.on ? s.isLinked : s.off}</span>
          {:else if waits(connector)}
            <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${t.connectors.signIn}: ${connector.name}`} onclick={() => (signingIn = connector.id)}>{t.connectors.signIn}</Button>
          {:else if swaps(connector)}
            <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${t.connectors.keyed.swap}: ${connector.name}`} onclick={() => (editing = connector)}>{t.connectors.keyed.swap}</Button>
          {:else}
            <Switch aria-label={t.connectors.turn(connector.name)} bind:checked={() => connector.on, (on) => turn(connector, on)} />
          {/if}
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
</section>

{#if editing}
  <ConnectorDialog connector={editing} onclose={() => (editing = undefined)} />
{/if}
{#if signing}
  <SignInDialog connector={signing} onclose={() => (signingIn = undefined)} />
{/if}
