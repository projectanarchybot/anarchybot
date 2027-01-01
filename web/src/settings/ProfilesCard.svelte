<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { BrowserProfile } from '../lib/protocol'
  import KeptRow from '../sites/KeptRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import ProfileDialog from './ProfileDialog.svelte'
  import SettingsCard from './SettingsCard.svelte'

  const app = useApp()
  const asking = new Asking()
  let profiles = $state.raw<BrowserProfile[]>([])
  void asking.run(async () => {
    profiles = await app.ask({ type: 'browserProfiles' })
  })

  /** `new` adds one; a profile changes it. */
  let editing = $state.raw<BrowserProfile | 'new'>()

  /** Another person's is only shown: the server lets their owner change it, and the server's. */
  const changes = ({ owner }: BrowserProfile) => app.owns || owner === app.workspace?.me?.id

  const nameOf = ({ name }: BrowserProfile) => name || t.profiles.first

  function detail({ agentIds, proxy, home }: BrowserProfile): string {
    const bots = agentIds.length === 0 ? t.profiles.nobody : list(app.agentsOf(agentIds).map((agent) => agent.name))
    if (home) return `${bots}, ${t.profiles.byHome(home.name)}`
    return proxy ? `${bots}, ${t.profiles.otherAddress}` : bots
  }
</script>

<SettingsCard group="navegador">
  {#snippet action()}
    <IconButton icon="plus" look="field" size={36} iconSize={16} label={t.profiles.add} onclick={() => (editing = 'new')} />
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    {#each profiles as profile (profile.id)}
      <li>
        <KeptRow title={nameOf(profile)} detail={detail(profile)} onopen={changes(profile) ? () => (editing = profile) : undefined}>
          {#snippet lead()}<span class="size-3.5 flex-none rounded-full" style:background="var(--{profile.color})"></span>{/snippet}
          {#snippet end()}{#if changes(profile)}<Icon name={more.chevronRight} class="text-muted" />{/if}{/snippet}
        </KeptRow>
      </li>
    {/each}
  </ul>
</SettingsCard>

{#if editing}
  <ProfileDialog profile={editing === 'new' ? undefined : editing} onclose={() => (editing = undefined)} onchange={(now) => (profiles = now)} />
{/if}
