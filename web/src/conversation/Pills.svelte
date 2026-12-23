<script module lang="ts">
  import { later } from '../lib/lazy'

  // Only while there is something to say of a bot.
  const activityPill = later(() => import('./ActivityPill.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { Request } from '../lib/protocol'
  import { t } from '../lib/texts'
  import { describe } from './describe'
  import LinkPill from './LinkPill.svelte'

  type Props = {
    conversation: ConversationView
    /** Little room: only who is working, or else the most urgent one. */
    brief?: boolean
    /** Requests already shown right below: nobody needs to be taken to them. */
    joined: Request[]
    onsee: (messageId: string) => void
  }
  let { conversation, brief = false, joined, onsee }: Props = $props()

  const app = useApp()
  const shown = $derived.by(() => {
    const all = conversation.activities.filter(
      (activity) => activity.state !== 'waiting' || !joined.some((one) => one.messageId === activity.messageId),
    )
    if (!brief) return all
    const working = all.filter((activity) => activity.state === 'working')
    return working.length > 0 ? working : all.slice(0, 1)
  })

  /**
   * What needs to be heard by someone who cannot see the pills. Of work in progress only that it
   * began, once: each step and each word would only repeat itself.
   */
  const spoken = $derived.by(() => {
    const expected = conversation.expected?.answer.agentId
    const answering = expected === undefined ? [] : [t.pill.answering(app.agent(expected).name)]
    const said = conversation.activities
      .filter((activity) => activity.state !== 'queued')
      .map((activity) =>
        activity.state === 'working' ? t.pill.answering(app.agent(activity.agentId).name) : describe(activity, (id) => app.agent(id)).title,
      )
    return [...new Set([...answering, ...said])].join('. ')
  })
</script>

<p class="sr-only" role="status">{app.link.state === 'offline' ? t.pill.offline : spoken}</p>

<LinkPill />
{#each shown as activity (activity.agentId)}
  {#await activityPill() then { default: ActivityPill }}
    <ActivityPill conversationId={conversation.id} {activity} onsee={() => activity.state === 'waiting' && onsee(activity.messageId)} />
  {/await}
{/each}
