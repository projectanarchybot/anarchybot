<script lang="ts">
  import type { When } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { timesOf } from './day'
  import { clockWhen } from './plan'
  import { clockTime, dayLetter, dayName, intervalName } from './words'

  type Props = { when: When }
  let { when = $bindable() }: Props = $props()

  const DAYS = [1, 2, 3, 4, 5, 6, 7]
  /** The hours of one routine, at most: as the server holds it to. */
  const MOST_TIMES = 12
  const INTERVALS = [15, 30, 60, 120, 240, 360, 720, 1440]
  /** The hours a window begins with, those of a working day. */
  const HOURS = { from: '08:00', to: '18:00' }
  const START: Record<When['kind'], () => When> = {
    clock: clockWhen,
    every: () => ({ kind: 'every', minutes: 240 }),
    call: () => ({ kind: 'call' }),
  }

  type Clock = Extract<When, { kind: 'clock' }>

  function setTimes(clock: Clock, [at = clock.at, ...also]: string[]) {
    when = { ...clock, at, also: also.length > 0 ? also : undefined }
  }

  /** The next whole hour after the last one that is not taken yet. */
  function addTime(clock: Clock) {
    const times = timesOf(clock)
    const taken = new Set(times.map((time) => Number(time.split(':')[0])))
    let hour = Number(times.at(-1)!.split(':')[0])
    do hour = (hour + 1) % 24
    while (taken.has(hour))
    setTimes(clock, [...times, `${String(hour).padStart(2, '0')}:00`])
  }
</script>

{#snippet weekdays(chosen: number[], choose: (days: number[]) => void, disabled = false)}
  <fieldset class="flex min-w-56 flex-1 gap-1" {disabled}>
    <legend class="sr-only">{t.routinesPage.days}</legend>
    {#each DAYS as day (day)}
      <label class="day">
        <input
          type="checkbox"
          class="finger"
          aria-label={dayName(day)}
          checked={chosen.includes(day)}
          onchange={(event) => {
            const others = chosen.filter((one) => one !== day)
            choose(event.currentTarget.checked ? [...others, day].sort() : others)
          }}
        />
        <span aria-hidden="true">{dayLetter(day)}</span>
      </label>
    {/each}
  </fieldset>
{/snippet}

{#snippet time(label: string, value: string, choose: (value: string) => void, wide = false)}
  <input
    type="time"
    class={['control h-10 tabular-nums max-mid:h-11', wide ? 'min-w-0 flex-1' : 'w-auto!']}
    aria-label={label}
    required
    value={value.padStart(5, '0')}
    oninput={(event) => choose(event.currentTarget.value)}
  />
{/snippet}

<Segmented
  label={t.routinesPage.when}
  fill
  options={(['clock', 'every', 'call'] as const).map((value) => ({ value, label: t.routinesPage.kinds[value] }))}
  bind:value={() => when.kind, (kind) => (when = START[kind]())}
/>

{#if when.kind === 'clock'}
  {const clock = $derived(when)}
  {const times = $derived(timesOf(clock))}
  <div class="flex flex-wrap items-center gap-x-1 gap-y-3">
    {@render weekdays(clock.days, (days) => (when = { ...clock, days }), clock.monthDay !== undefined)}
    {#if times.length === 1}{@render time(t.routinesPage.time, clock.at, (at) => (when = { ...clock, at }))}{/if}
  </div>
  {#if times.length > 1}
    <fieldset class="flex flex-col gap-2">
      <legend class="mb-2 font-medium">{t.routinesPage.time}</legend>
      {#each times as value, index (index)}
        <div class="flex items-center gap-2">
          {@render time(t.routinesPage.nthTime(index + 1), value, (next) => setTimes(clock, times.with(index, next)), true)}
          <IconButton icon="x" label={t.routinesPage.takeTime(clockTime(value))} size={44} onclick={() => setTimes(clock, times.toSpliced(index, 1))} />
        </div>
      {/each}
    </fieldset>
  {/if}
  {#if times.length < MOST_TIMES}
    <Button class="flex h-11 items-center gap-2 self-start px-4" onclick={() => addTime(clock)}><Icon name="plus" size={16} />{t.routinesPage.anotherTime}</Button>
  {/if}
  <Select
    aria-label={t.routinesPage.monthDay}
    value={String(when.monthDay ?? '')}
    onchoose={(day) => {
      if (when.kind === 'clock') when = { ...when, monthDay: day === '' ? undefined : Number(day) }
    }}
  >
    <option value="">{t.routinesPage.byWeek}</option>
    {#each { length: 31 }, index}
      <option value={String(index + 1)}>{t.routinesPage.dayOfMonth(index + 1)}</option>
    {/each}
  </Select>
{:else if when.kind === 'every'}
  <Select
    aria-label={t.routinesPage.interval}
    value={String(when.minutes)}
    onchoose={(minutes) => when.kind === 'every' && (when = { ...when, minutes: Number(minutes) })}
  >
    {#each new Set([...INTERVALS, when.minutes]) as minutes (minutes)}
      <option value={String(minutes)}>{intervalName(minutes)}</option>
    {/each}
  </Select>
  <SwitchLine
    name={t.routinesPage.onlyHours}
    get={() => when.kind === 'every' && when.from !== undefined}
    set={(on) => when.kind === 'every' && (when = on ? { ...when, ...HOURS } : { kind: 'every', minutes: when.minutes })}
  />
  {#if when.from !== undefined && when.to !== undefined}
    <div class="flex flex-wrap items-center gap-2">
      {@render time(t.routinesPage.fromHour, when.from, (from) => when.kind === 'every' && (when = { ...when, from }))}
      <span class="text-muted" aria-hidden="true">{t.routinesPage.toWord}</span>
      {@render time(t.routinesPage.toHour, when.to, (to) => when.kind === 'every' && (when = { ...when, to }))}
    </div>
    <div class="flex">
      {@render weekdays(when.days?.length ? when.days : DAYS, (days) => when.kind === 'every' && (when = { ...when, days: days.length === DAYS.length ? undefined : days }))}
    </div>
  {/if}
{:else}
  <p class="text-13 text-muted">{t.routinesPage.callHint}</p>
{/if}

<style>
  .day {
    position: relative;
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    max-width: 36px;
    aspect-ratio: 1;
    font-size: calc(12px * var(--letters, 1));
    font-weight: 500;
  }

  input[type='checkbox'] {
    position: absolute;
    inset: 0;
    appearance: none;
    border-radius: 50%;
    background: var(--field);
    cursor: pointer;
  }

  input[type='checkbox']:checked {
    background: var(--strong);
  }

  span {
    position: relative;
    color: var(--muted);
    pointer-events: none;
  }

  input:checked + span {
    color: var(--on-strong);
  }

  fieldset:disabled {
    opacity: 0.4;
  }
</style>
