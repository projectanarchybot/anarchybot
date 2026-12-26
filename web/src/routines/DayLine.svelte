<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import type { Routine } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import { arrange, minutesOf, today } from './day'
  import { todayName } from './words'

  type Props = { routines: Routine[] }
  let { routines }: Props = $props()

  const app = useApp()
  let room = $state(0)

  const time = $derived(now())
  const line = $derived(arrange(today(routines, time), minutesOf(time), room))
  const here = $derived(line.x(minutesOf(time)))
  const clock = (minutes: number) => `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, '0')}`
</script>

<section class="flex flex-none flex-col gap-1.5 rounded-[26px] bg-field p-4.5" aria-labelledby="day">
  <header class="flex items-center gap-2">
    <h2 class="flex-1 text-16 font-semibold" id="day">{t.routinesPage.today}</h2>
    <span class="text-13 text-muted">{todayName(time)}</span>
  </header>
  <!-- A line too long for the screen scrolls, with the keys too. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="overflow-x-auto [scrollbar-width:thin]" role="region" aria-label={t.routinesPage.dayLine} tabindex="0" bind:clientWidth={room}>
    <div class="relative h-51" style:width="{line.width}px">
      <span class="absolute top-[97px] left-5 h-1 rounded-full bg-line" style:width="{line.width - 20}px" aria-hidden="true"></span>
      <span class="absolute top-[97px] left-5 h-1 rounded-full bg-blue" style:width="{here - 20}px" aria-hidden="true"></span>
      <ol>
        {#each line.placed as one (`${one.id} ${one.minutes}`)}
          <li class={['absolute flex w-36 -translate-x-1/2 flex-col items-center gap-1 text-center', !one.above && 'top-27']} style:left="{one.x}px">
            <span class={['w-full truncate text-13 leading-[18px] font-medium', !one.above && 'order-2']}>{one.name}</span>
            <span class="order-1"><Bot agent={app.agent(one.agentId)} size={48} state={one.state} still={one.state !== 'working'} /></span>
            <span class="order-3 text-12 text-muted tabular-nums">{clock(one.minutes)}</span>
          </li>
        {/each}
      </ol>
      <span class="absolute top-[86px] flex h-6.5 w-14 -translate-x-1/2 items-center justify-center rounded-full bg-blue text-13 font-semibold text-on-strong tabular-nums" style:left="{here}px">
        {timeOfDay(time)}
      </span>
    </div>
  </div>
</section>
