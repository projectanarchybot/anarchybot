<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Connector } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Switch from '../ui/Switch.svelte'
  import ConnectorDialog from './ConnectorDialog.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'
  import SignInDialog from './SignInDialog.svelte'

  type Props = { connectors: Connector[]; wanted: boolean }
  let { connectors, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** `new` adds one; a connector changes it. */
  let editing = $state.raw<Connector | 'new'>()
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
    void asking.run(() => app.change({ type: 'putConnector', id, name, address, on }))
</script>

<SettingsCard group="conectores" {wanted}>
  {#snippet action()}
    <IconButton icon="plus" label={t.connectors.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (editing = 'new')} />
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if connectors.length === 0}<p class="text-13 text-muted">{t.connectors.none}</p>{/if}
  <ul class="flex flex-col gap-2">
    {#each connectors as connector (connector.id)}
      <ItemRow title={connector.name} detail={detail(connector)} wrong={connector.error !== undefined && !waits(connector)} onopen={() => (editing = connector)}>
        {#snippet start()}<BrandMark src={markAt(connector.address)} other={{ icon: 'plug', tone: 'green' }} />{/snippet}
        {#snippet end()}
          {#if waits(connector)}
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
</SettingsCard>

{#if editing}
  <ConnectorDialog connector={editing === 'new' ? undefined : editing} onclose={() => (editing = undefined)} />
{/if}
{#if signing}
  <SignInDialog connector={signing} onclose={() => (signingIn = undefined)} />
{/if}
