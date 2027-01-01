<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import TellCard from '../../ties/TellCard.svelte'
  import NoticesCard from '../NoticesCard.svelte'
  import PlacesCard from '../PlacesCard.svelte'
  import Columns from './Columns.svelte'
  import type { Part } from './part'

  let { settings, wanted }: Part = $props()

  const app = useApp()
</script>

<Columns>
  {#snippet first()}
    {#if app.owns}<NoticesCard notices={settings.notices} wanted={wanted === 'avisos'} />{/if}
    {#if app.participates}<TellCard />{/if}
  {/snippet}
  {#snippet second()}
    <PlacesCard notices={settings.notices} sessions={settings.sessions} />
  {/snippet}
</Columns>
