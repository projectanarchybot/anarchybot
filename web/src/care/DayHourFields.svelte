<script module lang="ts">
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { capitalized, dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Moments } from '../lib/protocol'

  /** As a time field takes it, with two digits for the hour. */
  export const clockOf = (at: number): string => timeOfDay(at).padStart(5, '0')

  export const momentSaid = (at: number): string => `${capitalized(dayOf(at, now()))}, ${timeOfDay(at)}`

  /** Why a moment cannot be gone back to, when it cannot. */
  export function momentRefused(at: number, moments: Moments | undefined): string | undefined {
    const earliest = moments?.earliest
    if (earliest === undefined) return t.care.moments.none
    if (at < earliest) return t.care.moments.earliest(momentSaid(earliest))
    return at <= Date.now() ? undefined : t.care.moments.future
  }
</script>

<script lang="ts">
  type Props = { day: string; hour: string; oninput: () => void }
  let { day = $bindable(), hour = $bindable(), oninput }: Props = $props()
</script>

<div class="flex gap-2">
  <input type="date" class="control h-12 min-w-0 flex-1 max-mid:text-16" aria-label={t.care.moments.day} required bind:value={day} {oninput} />
  <input type="time" class="control h-12 w-30! flex-none max-mid:text-16" aria-label={t.care.moments.hour} required data-autofocus bind:value={hour} {oninput} />
</div>
