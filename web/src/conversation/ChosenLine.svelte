<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import Select from '../ui/Select.svelte'

  /** Why the server chose who answers a message, and the way to ask another instead. */
  type Props = { conversation: ConversationView; message: MessageView; newest: boolean }
  let { conversation, message, newest }: Props = $props()

  const app = useApp()
  const chosen = $derived(message.answered)
  // Said of one of many only where it helps: the reason is worth repeating, "still the same one" is not.
  const shown = $derived(chosen && (chosen.why === 'role' || (chosen.why === 'last' && newest)))
  const others = $derived(choosable(app.agentsOf(conversation.agentIds)).filter((agent) => agent.id !== chosen?.agentId))

  const words = $derived.by(() => {
    if (!chosen) return ''
    const { name, role } = app.agent(chosen.agentId)
    if (chosen.why === 'last') return t.answeredLast(name)
    return role === '' ? t.answeredMatch(name) : t.answeredRole(name, role.charAt(0).toLocaleLowerCase() + role.slice(1))
  })
</script>

{#if shown}
  <p class="flex flex-wrap items-center gap-x-2 self-start text-13 text-muted">
    <Icon name="sparkle" size={16} />
    <span>{words}</span>
    {#if newest && others.length > 0}
      <Select look="bare" value="" aria-label={t.changeWho} onchoose={(agentId) => app.reassign(conversation, message, agentId)}>
        <option value="" disabled hidden>{t.change}</option>
        {#each others as agent (agent.id)}<option value={agent.id}>{agent.name}</option>{/each}
      </Select>
    {/if}
  </p>
{/if}
