<script lang="ts">
  import type { When } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import { clockWhen } from './plan'
  import { dayLetter, dayName, intervalName } from './words'

  type Props = { when: When }
  let { when = $bindable() }: Props = $props()

  const DAYS = [1, 2, 3, 4, 5, 6, 7]
  const INTERVALS = [15, 30, 60, 120, 240, 360, 720, 1440]
  const START: Record<When['kind'], () => When> = {
    clock: clockWhen,
    every: () => ({ kind: 'every', minutes: 240 }),
    call: () => ({ kind: 'call' }),
  }
</script>

<Segmented
  label={t.routinesPage.when}
  fill
  options={(['clock', 'every', 'call'] as const).map((value) => ({ value, label: t.routinesPage.kinds[value] }))}
  bind:value={() => when.kind, (kind) => (when = START[kind]())}
/>

{#if when.kind === 'clock'}
  <div class="flex flex-wrap items-center gap-x-1 gap-y-3">
    <fieldset class="flex min-w-56 flex-1 gap-1" disabled={when.monthDay !== undefined}>
      <legend class="sr-only">{t.routinesPage.days}</legend>
      {#each DAYS as day (day)}
        <label class="day">
          <input
            type="checkbox"
            class="finger"
            aria-label={dayName(day)}
            checked={when.days.includes(day)}
            onchange={(event) => {
              if (when.kind !== 'clock') return
              const others = when.days.filter((one) => one !== day)
              when = { ...when, days: event.currentTarget.checked ? [...others, day].sort() : others }
            }}
          />
          <span aria-hidden="true">{dayLetter(day)}</span>
        </label>
      {/each}
    </fieldset>
    <input
      type="time"
      class="control h-10 w-auto! tabular-nums max-mid:h-11"
      aria-label={t.routinesPage.time}
      required
      value={when.at.padStart(5, '0')}
      oninput={(event) => {
        if (when.kind === 'clock') when = { ...when, at: event.currentTarget.value }
      }}
    />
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
    onchoose={(minutes) => (when = { kind: 'every', minutes: Number(minutes) })}
  >
    {#each new Set([...INTERVALS, when.minutes]) as minutes (minutes)}
      <option value={String(minutes)}>{intervalName(minutes)}</option>
    {/each}
  </Select>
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
