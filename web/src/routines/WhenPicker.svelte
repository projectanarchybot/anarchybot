<script lang="ts">
  import type { When } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { clockWhen } from './plan'
  import { dayLetter, dayName, intervalName } from './words'

  type Props = { when: When }
  let { when = $bindable() }: Props = $props()

  const DAYS = [1, 2, 3, 4, 5, 6, 7]
  const INTERVALS = [15, 30, 60, 120, 240, 360, 720, 1440]
  /** The hours a window begins with, those of a working day. */
  const HOURS = { from: '08:00', to: '18:00' }
  const START: Record<When['kind'], () => When> = {
    clock: clockWhen,
    every: () => ({ kind: 'every', minutes: 240 }),
    call: () => ({ kind: 'call' }),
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

{#snippet time(label: string, value: string, choose: (value: string) => void)}
  <input
    type="time"
    class="control h-10 w-auto! tabular-nums max-mid:h-11"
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
  <div class="flex flex-wrap items-center gap-x-1 gap-y-3">
    {@render weekdays(when.days, (days) => when.kind === 'clock' && (when = { ...when, days }), when.monthDay !== undefined)}
    {@render time(t.routinesPage.time, when.at, (at) => when.kind === 'clock' && (when = { ...when, at }))}
  </div>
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
