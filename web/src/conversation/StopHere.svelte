<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import RowMenu from '../ui/RowMenu.svelte'

  /** The "…" of a bot in a group: stops it in this group alone, or lets it work here again. */
  type Props = { conversation: ConversationView; agent: Agent; onfail: (said: string) => void }
  let { conversation, agent, onfail }: Props = $props()

  const app = useApp()
  const stopped = $derived(conversation.group?.stopped.includes(agent.id) ?? false)

  function turn() {
    app.ask({ type: 'stopInGroup', conversationId: conversation.id, agentId: agent.id, stopped: !stopped }).catch((error: unknown) => onfail(why(error)))
  }
</script>

<RowMenu label={t.inGroup.botOptions(agent.name)} items={[{ name: stopped ? t.inGroup.resume : t.inGroup.stop, chosen: turn }]} />
