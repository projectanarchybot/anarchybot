<script lang="ts">
  import type { Grip } from '../folders/ListFolders.svelte'
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import type { Routine } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { routineHref } from '../lib/route'
  import Bot from '../ui/Bot.svelte'
  import BotStack from '../ui/BotStack.svelte'
  import Icon from '../ui/Icon.svelte'
  import Tag from '../ui/Tag.svelte'
  import { stateOf } from './day'
  import RoutineSwitch from './RoutineSwitch.svelte'
  import { briefWhen, cardStanding } from './words'

  type Props = { routines: Routine[]; selected?: string; grip?: Grip; onturn: (routine: Routine, on: boolean) => void }
  let { routines, selected, grip, onturn }: Props = $props()

  const app = useApp()
</script>

<div class="@container flex-none">
  <ul class="grid gap-x-3 gap-y-5 @min-[560px]:grid-cols-2 @min-[860px]:grid-cols-3 max-mid:gap-y-3">
    {#each routines as routine (routine.id)}
      {const agent = $derived(app.agent(routine.agentId))}
      {const said = $derived(cardStanding(routine, now()))}
      {const others = $derived((routine.also ?? []).map((id) => app.agent(id)))}
      {const current = $derived(routine.id === selected)}
      <!-- What is off is greyed by its colours, so that its words stay readable. -->
      <li class="relative min-w-0 rounded-3xl data-dropping:bg-blue-soft" {@attach grip?.(routine.id)}>
        <a
          href={routineHref(routine.id)}
          class={['flex h-full flex-col gap-3 rounded-3xl border bg-card p-4.5', current ? 'border-blue' : 'border-line', !routine.on && 'text-muted']}
          aria-current={current ? 'page' : undefined}
        >
          <span class="flex items-center gap-3 pr-14">
            <span class={['flex-none', !routine.on && 'opacity-60']}>
              {#if others.length > 0}
                <BotStack agents={[agent, ...others]} />
              {:else}
                <Bot {agent} size={44} state={routine.on ? stateOf(routine, now()) : undefined} still />
              {/if}
            </span>
            <span class="flex min-w-0 flex-col">
              <span class="truncate text-13 leading-[18px] text-muted">{[agent, ...others].map((one) => one.name).join(', ')}</span>
              <span class="truncate text-16 leading-[22px] font-semibold">{routine.name}</span>
            </span>
          </span>
          <span class="flex min-h-7.5 items-center gap-2">
            <span class={['flex h-7.5 min-w-0 items-center gap-1.5 rounded-full px-2.5 text-12 font-medium', routine.on ? 'bg-blue-soft text-blue-ink' : 'bg-field']}>
              <Icon name="alarmClock" size={14} class="flex-none" /><span class="truncate tabular-nums">{briefWhen(routine.when)}</span>
            </span>
            {#if routine.learned?.state === 'active'}<Tag tone="green" tall>{t.routinesPage.learned.tag}</Tag>{/if}
            <span class={['ml-auto text-right text-13', said.tone]}>{said.text}</span>
          </span>
        </a>
        <span class="absolute top-7 right-4.5 flex">
          <RoutineSwitch {routine} {onturn} />
        </span>
      </li>
    {/each}
  </ul>
</div>
