<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { stopwatch } from '../lib/format'
  import type { Activity } from '../lib/protocol'
  import { t } from '../lib/texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconName } from '../ui/icons'
  import Pill from '../ui/Pill.svelte'
  import { describe } from './describe'

  type Props = {
    activity: Activity
    onstop?: () => void
    onresume?: () => void
    /** Takes the person to the request that is waiting. */
    onsee?: () => void
  }
  let { activity, onstop, onresume, onsee }: Props = $props()

  const app = useApp()
  const agent = $derived(app.agent(activity.agentId))
  const text = $derived(describe(activity, (id) => app.agent(id).name))
</script>

<!-- With room, the button says what it does. In the narrow column it becomes its icon. -->
{#snippet action(label: string, icon: IconName, onclick: (() => void) | undefined)}
  <button
    type="button"
    class="flex h-10 flex-none items-center justify-center rounded-full bg-white font-semibold text-[#101214] disabled:opacity-60 @max-[359px]:w-10 @min-[360px]:px-4"
    aria-label={label}
    title={label}
    disabled={!onclick}
    {onclick}
  >
    <span class="@max-[359px]:hidden">{label}</span>
    <Icon name={icon} class="@min-[360px]:hidden" />
  </button>
{/snippet}

<Pill lit={activity.state === 'working'} top={text.top} bottom={text.bottom}>
  {#snippet lead()}<AgentBadge {agent} size={40} />{/snippet}
  {#snippet end()}
    {#if activity.state === 'working'}
      <span class="text-20 font-medium text-pill-green tabular-nums">{stopwatch(now() - activity.since)}</span>
      <button
        type="button"
        class="flex size-10 flex-none items-center justify-center rounded-full border-2 border-pill-red"
        aria-label={t.pill.stop(agent.name)}
        title={t.pill.stop(agent.name)}
        onclick={onstop}
      >
        <span class="size-[13px] rounded-[3px] bg-pill-red"></span>
      </button>
    {:else if activity.state === 'queued'}
      <span class="pr-1 text-20 font-medium text-pill-blue tabular-nums">{t.pill.position(activity.position)}</span>
    {:else if activity.state === 'waiting'}
      <button
        type="button"
        class="flex h-10 flex-none items-center justify-center rounded-full font-semibold @max-[359px]:w-10 @max-[359px]:bg-pill-orange-soft @max-[359px]:text-pill-orange @min-[360px]:bg-white @min-[360px]:px-4 @min-[360px]:text-[#101214]"
        aria-label={t.pill.seeRequest}
        title={t.pill.seeRequest}
        onclick={onsee}
      >
        <span class="@max-[359px]:hidden">{t.pill.seeRequest}</span>
        <Icon name="hand" class="@min-[360px]:hidden" />
      </button>
    {:else if activity.state === 'done'}
      <span class="flex size-10 flex-none items-center justify-center rounded-full bg-pill-green-soft text-pill-green">
        <Icon name="check" size={20} />
      </span>
    {:else if activity.state === 'stopped'}
      {@render action(t.pill.resume, 'play', onresume)}
    {:else if activity.state === 'failed' && activity.fix === 'retry'}
      {@render action(t.pill.retry, 'retry', onresume)}
    {:else if activity.state === 'failed'}
      {@render action(t.pill.connect, 'logIn', undefined)}
    {:else}
      {@render action(t.pill.raise, 'trendingUp', undefined)}
    {/if}
  {/snippet}
</Pill>
