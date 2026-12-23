<!-- Who takes part in a meeting by voice besides who is speaking, and who of them wants to. A
touch on one gives it the floor, as saying its name does. -->
<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { Meeting } from '../lib/protocol'
  import { doing } from '../conversation/describe'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'

  type Props = { conversation: ConversationView; meeting: Meeting; speaker: string }
  let { conversation, meeting, speaker }: Props = $props()

  const app = useApp()
  const size = $derived(narrow.current ? 48 : 64)
  const me = $derived(app.myName || t.owner)
  const others = $derived(meeting.bots.filter((bot) => bot.agentId !== speaker).map((bot) => app.agent(bot.agentId)))

  /** What it is at, when it is working, or what it does in the meeting. */
  function under(id: string, role: string): string {
    const at = conversation.activities.find((one) => one.agentId === id)
    if (at?.state === 'working' && at.step) return doing(at.step)
    return id === meeting.chair ? t.meetings.takesNotes : role
  }
</script>

{#snippet name(who: string, sub: string, tint = 'text-muted')}
  <span class="w-full truncate text-center leading-[19px] font-semibold">{who}</span>
  <span class={['w-full truncate text-center text-13', tint]}>{sub}</span>
{/snippet}

<ul class="flex w-full flex-wrap items-start justify-center gap-y-3 mid:gap-x-3" aria-label={t.meetings.who}>
  {#if !narrow.current}
    <li class="flex w-32 flex-col items-center gap-1.5">
      <span class="flex size-16 flex-none items-center justify-center rounded-full bg-strong text-24 font-semibold text-on-strong" aria-hidden="true">{me.charAt(0).toUpperCase()}</span>
      {@render name(t.you, t.meetings.conductor)}
    </li>
  {/if}
  {#each others as agent (agent.id)}
    {const hand = $derived(meeting.hands.includes(agent.id))}
    <li class="w-32 max-mid:w-18.5">
      <button type="button" class="flex w-full flex-col items-center gap-1.5" title={t.meetings.callOn(agent.name)} disabled={!app.participates} onclick={() => app.send(conversation, t.meetings.turnOf(agent.name))}>
        <span class="relative flex">
          <Bot {agent} {size} state={hand ? 'waiting' : 'resting'} />
          {#if hand}
            <span class="absolute -top-1.5 -right-1.5 flex size-7 items-center justify-center rounded-full bg-orange text-[#101214]"><Icon name="hand" size={16} /></span>
          {/if}
        </span>
        {@render name(agent.name, hand ? t.meetings.wantsToSpeak : under(agent.id, agent.role), hand ? 'font-medium text-orange-ink' : undefined)}
      </button>
    </li>
  {/each}
</ul>
