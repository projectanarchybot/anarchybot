<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import AccountCard from '../AccountCard.svelte'
  import OutCard from '../OutCard.svelte'
  import YouCard from '../YouCard.svelte'
  import ProfileYear from './ProfileYear.svelte'

  const app = useApp()
</script>

<YouCard />
<ProfileYear />
{#if app.participates}<OutCard />{/if}
{#if !app.owns}<AccountCard />{/if}
