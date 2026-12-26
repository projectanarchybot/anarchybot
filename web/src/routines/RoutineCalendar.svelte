<script lang="ts">
  import type { Snippet } from 'svelte'
  import { dayTitle, dayWord, shortWeekday } from '../agenda/when'
  import { mondayOf, monthDays, monthStart, weekDays } from '../agenda/week'
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { duration, list, startOfDay, timeOfDay } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { dateOf, minutesUntil, monthTitle } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { RoutineDay, RoutineEntry, Workspace } from '../lib/protocol'
  import { automationHref, conversationHref, routineHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Tag from '../ui/Tag.svelte'

  /** `views` chooses how to see the routines, at the start of the line of the arrows. */
  type Props = { workspace: Workspace; view: 'week' | 'month'; views: Snippet }
  let { workspace, view, views }: Props = $props()

  const app = useApp()
  /** How many faces a day shows before it only counts the rest. */
  const FACES = { week: 3, month: 2 }

  /** How many weeks or months from now what is shown is. */
  let turned = $state(0)
  let picked = $state<number>()

  const month = $derived(monthStart(roughNow(), view === 'month' ? turned : 0))
  // A number, so that the days are made again, and asked for, only when another week comes.
  const monday = $derived(mondayOf(roughNow(), turned))
  const days = $derived(view === 'month' ? monthDays(month) : weekDays(monday))
  const today = $derived(startOfDay(roughNow()))
  const chosen = $derived(picked !== undefined && days.includes(picked) ? picked : turned === 0 ? today : view === 'month' ? month : days[0]!)
  const steps = $derived(view === 'month' ? [t.agendaPage.previousMonth, t.agendaPage.nextMonth] : [t.agendaPage.previousWeek, t.agendaPage.nextWeek])

  const answer = latest(() => {
    // Anything that happens may have changed them.
    void workspace
    const question = {
      type: 'routineCalendar' as const,
      first: dateOf(days[0]!),
      days: days.length,
      chosen: dateOf(chosen),
      zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    }
    return () => app.ask(question)
  })
  const byDate = $derived(new Map<string, RoutineDay['agentIds']>((answer.value?.days ?? []).map((day) => [day.date, day.agentIds])))

  function turn(by: number) {
    turned += by
    picked = undefined
  }

  function nameOf(day: number, agentIds: string[]): string {
    const said = agentIds.length > 0 ? t.routinesPage.calendar.day(dayTitle(day), list(agentIds.map((id) => app.agent(id).name))) : dayTitle(day)
    // Who speaks to the screen says what is written on it: the name holds it.
    const weekday = view === 'week' ? `${shortWeekday(day)} ` : ''
    const rest = agentIds.length - FACES[view]
    const written = `${weekday}${new Date(day).getDate()}${rest > 0 ? ` +${rest}` : ''}`
    return view === 'week' || rest > 0 ? `${written}, ${said}` : said
  }

  function said({ status, at, tookMs, gave, repeats }: RoutineEntry): string {
    if (repeats) return t.routinesPage.calendar.repeats
    if (status !== undefined) return [timeOfDay(at), tookMs === undefined ? '' : duration(tookMs), gave ?? ''].filter(Boolean).join(', ')
    const minutes = minutesUntil(at, roughNow())
    if (startOfDay(at) !== today || minutes <= 0) return timeOfDay(at)
    return minutes < 60 ? t.routinesPage.calendar.minutesAway(minutes) : t.routinesPage.calendar.hoursAway(Math.floor(minutes / 60))
  }

  function tag({ kind, status, at }: RoutineEntry): { tone?: 'green' | 'red'; text: string } {
    if (status === undefined) return { text: timeOfDay(at) }
    if (status === 'done') return { tone: 'green', text: t.routinesPage.calendar.made }
    if (status === 'failed') return { tone: 'red', text: t.routinesPage.calendar.failed }
    const words: Record<string, string> = kind === 'automation' ? t.automations.states : t.routinesPage.status
    return { text: words[status] ?? status }
  }

  const hrefOf = ({ kind, id, conversationId }: RoutineEntry): string =>
    conversationId ? conversationHref(conversationId) : kind === 'routine' ? routineHref(id) : automationHref(id)
</script>

<div class="flex flex-col gap-3">
  <div class="flex flex-wrap items-center gap-2">
    {@render views()}
    <span class="flex-1"></span>
    <IconButton icon="chevronLeft" label={steps[0]!} size={44} onclick={() => turn(-1)} />
    <IconButton icon={more.chevronRight} label={steps[1]!} size={44} onclick={() => turn(1)} />
  </div>
  <!-- A week says its days by their numbers; a month needs its name. -->
  {#if view === 'month'}<h2 class="text-15 font-semibold" aria-live="polite">{monthTitle(new Date(month), roughNow())}</h2>{/if}
  {#if answer.failure}<Alert>{answer.failure}</Alert>{/if}
  {#if view === 'month'}
    <div class="grid grid-cols-7 text-center text-12 text-muted lowercase" aria-hidden="true">
      {#each days.slice(0, 7) as day (day)}<span>{shortWeekday(day)}</span>{/each}
    </div>
  {/if}
  <div class="grid grid-cols-7 gap-1" role="group" aria-label={t.routinesPage.calendar.days}>
    {#each days as day (day)}
      {const agents = $derived(byDate.get(dateOf(day)) ?? [])}
      {const outside = $derived(view === 'month' && new Date(day).getMonth() !== new Date(month).getMonth())}
      <button
        type="button"
        class={['flex min-w-0 flex-col items-center gap-1 rounded-2xl py-2 hover:bg-field/60', view === 'week' ? 'min-h-32' : 'min-h-16']}
        aria-pressed={day === chosen}
        aria-current={day === today ? 'date' : undefined}
        aria-label={nameOf(day, agents)}
        onclick={() => (picked = day)}
      >
        {#if view === 'week'}<span class="text-12 text-muted lowercase">{shortWeekday(day)}</span>{/if}
        <span
          class={[
            'flex size-7.5 items-center justify-center rounded-full font-semibold tabular-nums',
            day === chosen ? 'bg-strong text-on-strong' : day === today && 'border border-strong',
            outside && day !== chosen && 'text-muted',
          ]}
        >
          {new Date(day).getDate()}
        </span>
        <span class={['flex items-center justify-center gap-0.5', view === 'week' ? 'flex-col' : 'flex-wrap']} aria-hidden="true">
          {#each agents.slice(0, FACES[view]) as id (id)}<Bot agent={app.agent(id)} size={view === 'week' ? 28 : 18} still />{/each}
          {#if agents.length > FACES[view]}<span class="text-12 text-muted">+{agents.length - FACES[view]}</span>{/if}
        </span>
      </button>
    {/each}
  </div>

  <section class="flex flex-col gap-2 border-t border-line pt-3" aria-labelledby="calendar-day">
    <h2 class="text-16 font-semibold first-letter:uppercase" id="calendar-day">{dayWord(chosen, roughNow())}</h2>
    {#if answer.value}
      <ul class="flex flex-col gap-1">
        {#each answer.value.entries as entry (`${entry.id} ${entry.at}`)}
          {const word = $derived(tag(entry))}
          <li>
            <a class="flex min-h-14 items-center gap-3 rounded-[20px] px-2 hover:bg-field/60" href={hrefOf(entry)}>
              <Bot agent={app.agent(entry.agentId)} size={36} still />
              <span class="flex min-w-0 flex-1 flex-col">
                <span class="truncate text-15 font-semibold">{entry.name}</span>
                <span class="truncate text-13 text-muted tabular-nums">{said(entry)}</span>
              </span>
              {#if word.tone || entry.status !== undefined}
                <Tag tone={word.tone}>{word.text}</Tag>
              {:else}
                <span class="text-13 text-muted tabular-nums">{word.text}</span>
              {/if}
            </a>
          </li>
        {:else}
          <li class="text-muted">{t.routinesPage.calendar.nothing}</li>
        {/each}
      </ul>
    {/if}
  </section>
</div>
