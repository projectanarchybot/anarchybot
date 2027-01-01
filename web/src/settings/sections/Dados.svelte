<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import DataCard from '../../sites/DataCard.svelte'
  import PasswordsCard from '../../sites/PasswordsCard.svelte'
  import NotesCard from '../../ties/NotesCard.svelte'
  import { showsGroup } from '../groups'
  import LeavingCard from '../LeavingCard.svelte'
  import LoginsCard from '../LoginsCard.svelte'
  import ProfilesCard from '../ProfilesCard.svelte'
  import VaultCard from '../VaultCard.svelte'
  import type { Part } from './part'

  let { workspace, settings, wanted }: Part = $props()

  const app = useApp()
</script>

{#if showsGroup(app, 'dados', wanted)}<DataCard wanted={wanted === 'dados'} />{/if}
{#if showsGroup(app, 'senhas', wanted)}
  <PasswordsCard wanted={wanted === 'senhas'} />
  {#if workspace.browser}
    <ProfilesCard />
    <LoginsCard />
  {/if}
{/if}
{#if app.owns}<NotesCard />{/if}
{#if showsGroup(app, 'cofre', wanted)}<VaultCard secrets={settings.secrets} agents={workspace.agents} wanted={wanted === 'cofre'} />{/if}
<!-- Old conversations are each person's own, and who has no card of the backup finds the bin here. -->
{#if !app.owns && app.participates}<LeavingCard wanted={wanted === 'backup'} bin />{/if}
