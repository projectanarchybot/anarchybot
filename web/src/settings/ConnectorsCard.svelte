<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Connector } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Switch from '../ui/Switch.svelte'
  import ConnectorDialog from './ConnectorDialog.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { connectors: Connector[]; wanted: boolean }
  let { connectors, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** `new` adds one; a connector changes it. */
  let editing = $state.raw<Connector | 'new'>()

  function detail({ error, tools }: Connector): string {
    if (error) return t.connectors.errors[error]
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
      <ItemRow title={connector.name} detail={detail(connector)} wrong={connector.error !== undefined} onopen={() => (editing = connector)}>
        {#snippet end()}
          <Switch aria-label={t.connectors.turn(connector.name)} bind:checked={() => connector.on, (on) => turn(connector, on)} />
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
</SettingsCard>

{#if editing}
  <ConnectorDialog connector={editing === 'new' ? undefined : editing} onclose={() => (editing = undefined)} />
{/if}
