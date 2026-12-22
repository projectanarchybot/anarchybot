<script lang="ts">
  import { untrack } from 'svelte'
  import { choosable } from '../lib/agents'
  import type { Agent, Secret, SettingsQuestion } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import ItemDialog from './ItemDialog.svelte'

  /** Without a secret, keeps a new one. */
  type Props = { secret?: Secret; agents: Agent[]; onclose: () => void }
  let { secret, agents, onclose }: Props = $props()

  let name = $state(untrack(() => secret?.name ?? ''))
  /** Lives only while the dialog is open. */
  let value = $state('')
  let agentIds = $state(untrack(() => [...(secret?.agentIds ?? [])]))

  function save(): SettingsQuestion {
    return { type: 'putSecret', id: secret?.id ?? newId(), name: name.trim(), value: value || undefined, agentIds }
  }
</script>

<ItemDialog
  title={secret ? t.vault.change : t.vault.add}
  bind:name
  save={() => (!secret && value === '' ? undefined : save())}
  removal={secret && {
    label: t.vault.remove,
    title: t.vault.removeTitle(secret.name),
    text: t.vault.removeText,
    question: { type: 'removeSecret', id: secret.id },
  }}
  {onclose}
>
  <Field label={secret ? t.vault.newValue : t.vault.value}>
    {#snippet children(field)}
      <SecretInput {field} bind:value placeholder={secret ? t.keepEmpty : undefined} />
    {/snippet}
  </Field>
  <fieldset>
    <legend class="mb-1 font-medium">{t.vault.who}</legend>
    {#each choosable(agents) as agent (agent.id)}
      <label class="flex min-h-11 items-center gap-3">
        <AgentBadge {agent} size={28} />
        <span class="flex-1">{agent.name}</span>
        <input type="checkbox" class="size-5 accent-blue" value={agent.id} bind:group={agentIds} />
      </label>
    {/each}
  </fieldset>
</ItemDialog>
