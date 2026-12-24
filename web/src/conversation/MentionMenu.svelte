<script module lang="ts">
  /** Where the text field points a screen reader to while the arrows move. */
  export const optionId = (agentId: string): string => `call-${agentId}`
  /** Stands for everyone among the ids of the agents, which are never this. */
  export const EVERYONE_ID = '@'
</script>

<script lang="ts">
  import type { Activity, Agent } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Bot from '../ui/Bot.svelte'
  import BotStack from '../ui/BotStack.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  type Props = {
    id: string
    agents: Agent[]
    presentIds: string[]
    activities: Activity[]
    inline: boolean
    /** What was typed, for when it is nobody's name. */
    query: string
    /** The one Enter calls. None on a touch screen, where a finger chooses. */
    at: number
    onpick: (agent: Agent) => void
    /** The row that calls every bot of the group, after the bots. */
    everyone: boolean
    oneveryone: () => void
    /** Nobody has the name typed: makes an agent with it. */
    oncreate: () => void
    /** The focus left the list. */
    onblur: (event: FocusEvent) => void
  }
  let { id, agents, presentIds, activities, inline, query, at, onpick, everyone, oneveryone, oncreate, onblur }: Props = $props()

  const INKS: Partial<Record<Activity['state'], string>> = { waiting: 'text-orange-ink', working: 'text-green-ink' }

  function situation(agent: Agent): { text: string; ink: string } {
    const state = activities.find((activity) => activity.agentId === agent.id)?.state
    if (state) return { text: t.agentState[state], ink: INKS[state] ?? 'text-muted' }
    return { text: presentIds.includes(agent.id) ? '' : t.joins, ink: 'text-muted' }
  }

  const present = $derived(agents.filter((agent) => presentIds.includes(agent.id)).slice(0, 3))
  const rowClass = (marked: boolean) => ['flex h-14 w-full flex-none items-center gap-3 rounded-[18px] px-2.5 text-left', marked ? 'bg-field' : 'hover:bg-field/60']

  const keepInView = (option: HTMLElement) => option.scrollIntoView({ block: 'nearest' })
</script>

<!-- Pressing here must not take the focus from the text being written. -->
<div
  class={['menu', inline && 'inline']}
  role="presentation"
  data-mentions
  onmousedown={(event) => event.preventDefault()}
  onfocusout={onblur}
>
  {#if agents.length > 0 || everyone}
    <div class="flex flex-col gap-1" role="listbox" {id} aria-label={t.callAgent}>
      {#each agents as agent, index (agent.id)}
        {const now = $derived(situation(agent))}
        <button
          type="button"
          role="option"
          id={optionId(agent.id)}
          tabindex="-1"
          aria-selected={index === at}
          class={rowClass(index === at)}
          onclick={() => onpick(agent)}
          {@attach index === at && keepInView}
        >
          <Bot {agent} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate leading-5 font-semibold">{agent.name}</span>
            <span class="truncate text-13 leading-[18px] text-muted">{agent.role}</span>
          </span>
          <span class={['flex-none text-13', now.ink]}>{now.text}</span>
          {#if index === at}<Icon name="cornerDownLeft" size={16} />{/if}
        </button>
      {/each}
      {#if everyone}
        {const marked = $derived(at === agents.length)}
        <button
          type="button"
          role="option"
          id={optionId(EVERYONE_ID)}
          tabindex="-1"
          aria-selected={marked}
          class={rowClass(marked)}
          onclick={oneveryone}
          {@attach marked && keepInView}
        >
          <BotStack agents={present} size={24} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate leading-5 font-semibold">@{t.everyone}</span>
            <span class="truncate text-13 leading-[18px] text-muted">{t.everyoneHelp}</span>
          </span>
          {#if marked}<Icon name="cornerDownLeft" size={16} />{/if}
        </button>
      {/if}
    </div>
  {:else}
    <div class="flex h-14 items-center gap-3 px-2.5">
      <p class="min-w-0 flex-1 truncate text-muted" role="status">{t.nobodyCalled(query)}</p>
      <Button onclick={oncreate}>{t.createBot}</Button>
    </div>
  {/if}
</div>

<style>
  .menu {
    position: absolute;
    z-index: 10;
    bottom: calc(100% + 8px);
    left: 0;
    width: min(440px, 100%);
    max-height: min(312px, 50dvh);
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 26px;
    background: var(--card);
    box-shadow: 0 18px 48px #00000033;
    scrollbar-width: thin;
    animation: rise 120ms ease-out;
  }

  .inline {
    position: static;
    flex: none;
    width: 100%;
    max-height: 240px;
    box-shadow: none;
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
