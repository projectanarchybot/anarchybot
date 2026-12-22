<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/texts'
  import ActivityPill from './ActivityPill.svelte'
  import { describe } from './describe'
  import LinkPill from './LinkPill.svelte'

  type Props = {
    conversation: ConversationView
    /** Little room: only who is working, or else the most urgent one. */
    brief?: boolean
    onsee: (messageId: string) => void
  }
  let { conversation, brief = false, onsee }: Props = $props()

  const app = useApp()
  const shown = $derived.by(() => {
    const all = conversation.activities
    if (!brief) return all
    const working = all.filter((activity) => activity.state === 'working')
    return working.length > 0 ? working : all.slice(0, 1)
  })

  /** What needs to be heard by someone who cannot see the pills. Work in progress would only repeat itself. */
  const spoken = $derived(
    conversation.activities
      .filter((activity) => activity.state !== 'working' && activity.state !== 'queued')
      .map((activity) => describe(activity, (id) => app.agent(id)).bottom)
      .join('. '),
  )
</script>

<p class="sr-only" role="status">{app.link.state === 'offline' ? t.pill.offline : spoken}</p>

<LinkPill />
{#each shown as activity (activity.agentId)}
  <ActivityPill
    {activity}
    onstop={app.participates ? () => app.stop(conversation.id, activity.agentId) : undefined}
    onresume={app.participates ? () => app.resume(conversation.id, activity.agentId) : undefined}
    onwait={app.participates ? () => app.waitReset(conversation.id, activity.agentId) : undefined}
    onsee={() => activity.state === 'waiting' && onsee(activity.messageId)}
  />
{/each}
