<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ProviderInfo } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { isAi } from './ais'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt } from '../ui/brands'
  import IconButton from '../ui/IconButton.svelte'
  import Tag from '../ui/Tag.svelte'
  import ItemRow from './ItemRow.svelte'
  import ServiceDialog from './ServiceDialog.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { providers: ProviderInfo[]; wanted: boolean }
  let { providers, wanted }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  // The two the program knows are looked after with the accounts.
  const own = $derived(providers.filter((one) => !isAi(one.id)))

  /** `new` adds one; a service changes it. */
  let editing = $state.raw<ProviderInfo | 'new'>()

  /** The key says more than the address, when there is one to show. */
  function detail({ address, keyEnd }: ProviderInfo): string {
    if (keyEnd) return t.services.keyEnding(keyEnd)
    return new URL(address).host
  }
</script>

<SettingsCard group="servicos" {wanted}>
  {#snippet action()}
    <!-- One typed by its address is of the advanced mode: the known ones are linked by their names, with the accounts. -->
    {#if app.advanced}<IconButton icon="plus" label={t.services.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (editing = 'new')} />{/if}
  {/snippet}
  {#if own.length === 0}<p class="text-13 text-muted">{t.services.none}</p>{/if}
  <ul class="flex flex-col gap-2">
    {#each own as provider (provider.id)}
      <ItemRow title={provider.name} detail={detail(provider)} onopen={() => (editing = provider)}>
        {#snippet start()}<BrandMark src={markAt(provider.address)} other={{ icon: 'globe', tone: 'blue' }} />{/snippet}
        {#snippet end()}
          <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
  <p class="text-13 text-muted">{t.services.note(computer.of)}</p>
</SettingsCard>

{#if editing}
  <ServiceDialog provider={editing === 'new' ? undefined : editing} onclose={() => (editing = undefined)} />
{/if}
