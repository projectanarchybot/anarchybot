<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { daysBetween, timeOfDay } from '../lib/format'
  import { shortDay } from '../lib/page-format'
  import type { LimitWindow } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Meter from '../ui/Meter.svelte'
  import { leftOf, timeLeft, toneOf } from './limits'

  type Props = { window: LimitWindow }
  let { window: shown }: Props = $props()

  const BARS = { green: 'var(--green)', orange: 'var(--orange)', red: 'var(--red)' }
  const INKS = { green: 'text-green-ink', orange: 'text-orange-ink', red: 'text-red-ink' }

  const weekday = new Intl.DateTimeFormat(t.language, { weekday: 'long' })

  /** A day to come, as told in passing: "today", "tomorrow", a day of this week, or a date. */
  function dayAhead(at: number): string {
    const ahead = -daysBetween(at, now())
    if (ahead <= 0) return t.today
    if (ahead === 1) return t.tomorrow
    // Portuguese drops the ending of the days of the week when speaking.
    return ahead < 7 ? weekday.format(at).replace('-feira', '') : shortDay(at)
  }

  function title({ name, minutes }: LimitWindow): string {
    const length = minutes === undefined ? undefined : t.limits.length(minutes)
    if (name === undefined) return length ?? t.limits.window
    return length === undefined ? name : `${name}, ${length}`
  }

  function renews({ resetsAt, usedPercent }: LimitWindow): string {
    if (resetsAt !== undefined) return t.limits.renews(`${dayAhead(resetsAt)}, ${timeOfDay(resetsAt)}`)
    // A window that has not started counting says so by having nothing used.
    return usedPercent === 0 ? t.limits.renewsOnUse : t.limits.renewsUnknown
  }

  const left = $derived(leftOf(shown))
  const tone = $derived(toneOf(shown))
  const mark = $derived(timeLeft(shown, now()))
  const warning = $derived.by(() => {
    if (left === 0) return t.limits.reached
    return shown.runsOutAt === undefined ? undefined : t.limits.runsOut(dayAhead(shown.runsOutAt))
  })
</script>

<div class="flex flex-col gap-1.5">
  <p class="flex justify-between gap-3 leading-5">
    <span class="font-medium">{title(shown)}</span>
    <span class={['font-semibold tabular-nums', tone !== 'green' && INKS[tone]]}>{left === undefined ? t.limits.unknown : t.limits.left(left)}</span>
  </p>
  <div class="relative py-1">
    <Meter value={(left ?? 0) / 100} bars={40} height={16} color={BARS[tone]} />
    {#if mark !== undefined}
      <span class="absolute inset-y-0 w-[3px] rounded-full bg-ink" style:left="min(calc(100% - 3px), {mark * 100}%)" aria-hidden="true"></span>
    {/if}
  </div>
  <p class="flex justify-between gap-3 text-13 leading-[18px] tabular-nums">
    <span class="text-muted">{renews(shown)}</span>
    {#if warning}<span class={['text-right font-medium', INKS[tone]]}>{warning}</span>{/if}
  </p>
</div>
