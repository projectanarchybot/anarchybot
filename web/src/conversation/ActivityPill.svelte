<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { stopwatch } from '../lib/format'
  import type { Activity } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { agentHref, conversationHref, settingsHref, USAGE } from '../lib/route'
  import { nameOf, nextOf } from '../limits/limits'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'
  import Pill from '../ui/Pill.svelte'
  import { describe } from './describe'

  type Props = {
    conversationId: string
    activity: Activity
    /** Takes the person to the request that is waiting. Outside the conversation, that is to open it. */
    onsee?: () => void
  }
  let { conversationId, activity, onsee = () => (location.hash = conversationHref(conversationId)) }: Props = $props()

  const app = useApp()
  const agent = $derived(app.agent(activity.agentId))
  const coming = $derived(app.current?.id === conversationId ? app.current.writing(activity.agentId) : undefined)
  const text = $derived(describe(activity, (id) => app.agent(id), app.workspace, coming))

  const atLimit = $derived(activity.state === 'failed' && activity.kind === 'quotaExceeded')
  // What may take over is asked for when the limit is told, and only of whoever may choose it.
  $effect(() => {
    if (atLimit && app.owns) void app.askLimits().catch(() => {})
  })
  /** The next account of the order, while the one in use is at its limit. */
  const next = $derived.by(() => {
    const engine = agent?.engine
    if (!atLimit || !app.owns || !app.limits || !engine || engine === 'acp' || agent.model.startsWith('@')) return
    const stopped = app.limits.some((one) => one.engine === engine && one.inUse && one.state === 'limited')
    return stopped ? nextOf(app.limits, engine) : undefined
  })
  /** The server takes up what the limit held. A refusal is already logged by the connection. */
  const use = (id: string) => void app.change({ type: 'useAccount', id }).catch(() => {})

  const stop = () => app.stop(conversationId, activity.agentId)
  const resume = () => app.resume(conversationId, activity.agentId)
</script>

<!-- With room, the button says what it does. In the narrow column it becomes its icon. -->
{#snippet action(label: string, icon: IconName, onclick: (() => void) | undefined, narrow = '')}
  {#if onclick}
    <button
      type="button"
      class={[
        'finger flex h-10 flex-none items-center justify-center rounded-full bg-white font-semibold text-[#101214] @max-[360px]:w-10 @min-[360px]:px-4',
        narrow,
      ]}
      aria-label={label}
      title={label}
      {onclick}
    >
      <span class="@max-[360px]:hidden">{label}</span>
      <!-- The icon has its own display, which a class cannot take away. -->
      <span class="flex @min-[360px]:hidden"><Icon name={icon} /></span>
    </button>
  {/if}
{/snippet}

<Pill lit={activity.state === 'working'} {...text}>
  {#snippet lead()}<Bot {agent} size={40} state={app.stateOf(agent.id)} />{/snippet}
  {#snippet end()}
    {#if activity.state === 'working'}
      <span class="text-20 font-medium text-pill-green tabular-nums">{stopwatch(now() - activity.since)}</span>
      {#if app.participates}
        <button
          type="button"
          class="finger flex size-10 flex-none items-center justify-center rounded-full border-2 border-pill-red"
          aria-label={t.pill.stop(agent.name)}
          title={t.pill.stop(agent.name)}
          onclick={stop}
        >
          <span class="size-[13px] rounded-[3px] bg-pill-red"></span>
        </button>
      {/if}
    {:else if activity.state === 'queued'}
      <span class="pr-1 text-20 font-medium text-pill-blue tabular-nums">{t.pill.position(activity.position)}</span>
    {:else if activity.state === 'waiting'}
      {@render action(t.pill.seeRequest, 'hand', onsee, '@max-[360px]:bg-pill-orange-soft @max-[360px]:text-pill-orange')}
    {:else if activity.state === 'done'}
      <IconTile icon="check" tone="pillGreen" size={40} />
    {:else if activity.state === 'stopped' || (activity.state === 'failed' && activity.kind === 'repeating')}
      {@render action(t.pill.resume, 'play', app.participates ? resume : undefined)}
    {:else if activity.state === 'paused' || activity.state === 'held'}
      {@render action(t.pill.cancel, 'x', app.participates ? stop : undefined)}
    {:else if activity.state === 'failed' && activity.resetsAt !== undefined}
      {@render action(t.pill.waitReset, 'clock', app.participates ? () => app.waitReset(conversationId, activity.agentId) : undefined)}
    {:else if activity.state === 'failed' && activity.kind === 'signedOut'}
      {@render action(t.pill.connect, 'logIn', app.owns ? () => (location.hash = settingsHref('modelos')) : undefined)}
    {:else if activity.state === 'failed'}
      {@render action(t.pill.retry, 'retry', app.participates ? resume : undefined)}
    {:else if activity.of === 'you'}
      {@render action(t.pill.raise, 'trendingUp', app.manages ? () => (location.hash = USAGE) : undefined)}
    {:else}
      {const raise = $derived(activity.of === 'all' ? settingsHref('limite') : agentHref(activity.agentId))}
      {@render action(t.pill.raise, 'trendingUp', app.owns ? () => (location.hash = raise) : undefined)}
    {/if}
  {/snippet}
</Pill>
{#if next}
  <Button class="h-11 self-center px-4.5" onclick={() => use(next.id)}>{t.limits.useNamedNow(nameOf(next))}</Button>
{/if}
