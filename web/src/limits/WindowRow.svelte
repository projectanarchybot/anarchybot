<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import type { LimitWindow } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Meter from '../ui/Meter.svelte'
  import { BARS, INKS, leftOf, timeLeft, toneOf } from './limits'
  import { renews, warningOf } from './when'

  type Props = { window: LimitWindow }
  let { window: shown }: Props = $props()

  function title({ name, minutes }: LimitWindow): string {
    const length = minutes === undefined ? undefined : t.limits.length(minutes)
    if (name === undefined) return length ?? t.limits.window
    return length === undefined ? name : `${name}, ${length}`
  }

  const left = $derived(leftOf(shown))
  const tone = $derived(toneOf(shown))
  const mark = $derived(timeLeft(shown, now()))
  const warning = $derived(warningOf(shown, now()))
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
    <span class="text-muted">{renews(shown, now())}</span>
    {#if warning}<span class={['text-right font-medium', INKS[tone]]}>{warning}</span>{/if}
  </p>
</div>
