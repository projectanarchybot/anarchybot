<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { list } from '../lib/format'
  import { namesOf } from '../lib/page-agents'
  import type { Agent, Secret } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import ItemRow from './ItemRow.svelte'
  import SecretDialog from './SecretDialog.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { secrets: Secret[]; agents: Agent[]; wanted: boolean }
  let { secrets, agents, wanted }: Props = $props()

  const app = useApp()
  /** `new` keeps one more; a secret changes it. */
  let editing = $state.raw<Secret | 'new'>()

  const users = ({ agentIds }: Secret): string => {
    const names = namesOf(agents, agentIds)
    return names.length === 0 ? t.vault.unused : t.vault.usedBy(list(names))
  }
</script>

<SettingsCard group="cofre" {wanted}>
  {#snippet action()}
    <IconButton icon="plus" label={t.vault.add} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (editing = 'new')} />
  {/snippet}
  <ul class="flex flex-col gap-2">
    {#each secrets as secret (secret.id)}
      <ItemRow title={secret.name} detail={users(secret)} onopen={() => (editing = secret)}>
        {#snippet end()}
          <span class="text-13 text-muted tabular-nums">•••• {secret.end}</span>
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
  <p class="text-13 text-muted">{t.vault.note}</p>
</SettingsCard>

{#if editing}
  <SecretDialog secret={editing === 'new' ? undefined : editing} {agents} onclose={() => (editing = undefined)} />
{/if}
