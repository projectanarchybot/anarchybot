<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import TellCard from '../../ties/TellCard.svelte'
  import ExceptionsCard from '../ExceptionsCard.svelte'
  import NoticesCard from '../NoticesCard.svelte'
  import PlacesCard from '../PlacesCard.svelte'
  import QuietCard from '../QuietCard.svelte'
  import SoundCard from '../SoundCard.svelte'
  import Columns from './Columns.svelte'
  import type { Part } from './part'

  let { settings, wanted }: Part = $props()

  const app = useApp()
</script>

<Columns>
  {#snippet first()}
    {#if app.owns}<NoticesCard notices={settings.notices} wanted={wanted === 'avisos'} />{/if}
    <ExceptionsCard />
    {#if app.participates}<TellCard />{/if}
  {/snippet}
  {#snippet second()}
    <PlacesCard notices={settings.notices} />
    <QuietCard />
    <SoundCard />
  {/snippet}
</Columns>
