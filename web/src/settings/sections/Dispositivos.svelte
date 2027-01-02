<script lang="ts">
  import ServersCard from '../../anywhere/ServersCard.svelte'
  import LinkCard from '../../care/LinkCard.svelte'
  import { useApp } from '../../lib/app.svelte'
  import AccessCard from '../AccessCard.svelte'
  import EntriesCard from '../EntriesCard.svelte'
  import ExtensionCard from '../ExtensionCard.svelte'
  import { extensionStore } from '../extensionStore'
  import { showsGroup } from '../groups'
  import InstallCard from '../InstallCard.svelte'
  import WayCard from '../WayCard.svelte'
  import type { Part } from './part'

  let { settings, wanted }: Part = $props()

  const app = useApp()
  const store = $derived(extensionStore(app))
</script>

{#if showsGroup(app, 'acesso', wanted)}<AccessCard sessions={settings.sessions} wanted={wanted === 'acesso'} />{/if}
<EntriesCard />
<LinkCard />
<!-- Who only watches has no bot to give a tab to. -->
{#if store}<ExtensionCard {store} />{/if}
<InstallCard />
<WayCard />
<!-- Who has no "Usar de qualquer lugar" keeps their servers beside their devices. -->
{#if !app.owns}<ServersCard />{/if}
