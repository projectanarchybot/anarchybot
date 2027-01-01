<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import AccountCard from '../AccountCard.svelte'
  import OutCard from '../OutCard.svelte'
  import YouCard from '../YouCard.svelte'
  import type { Part } from './part'
  import ProfileYear from './ProfileYear.svelte'

  // Every section is given the same, and this one needs none of it.
  let {}: Part = $props()

  const app = useApp()
</script>

<YouCard />
<ProfileYear />
{#if app.participates}<OutCard />{/if}
{#if !app.owns}<AccountCard />{/if}
