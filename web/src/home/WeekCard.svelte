<script lang="ts">
  import { t } from '../lib/page-texts'
  import { priceOf } from '../lib/page-format'
  import type { WeekNumber } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'

  /** The numbers that make a week good for the person, as they stand. */
  type Props = { week: WeekNumber[]; onchange?: () => void }
  let { week, onchange }: Props = $props()

  function standing({ done, of, currency }: WeekNumber): string {
    if (done === undefined) return t.offering.uncounted
    const said = (value: number) => (currency ? priceOf({ cents: value, currency }) : String(value))
    return t.offering.of(said(done), said(of))
  }
</script>

<section class="flex flex-col rounded-3xl surface p-5" aria-labelledby="week">
  <div class="mb-3 flex items-center gap-3">
    <IconTile icon="chartColumn" tone="green" />
    <h2 class="min-w-0 flex-1 text-16 font-semibold" id="week">{t.offering.weekTitle}</h2>
    {#if onchange}<Button class="h-11 px-4" onclick={onchange}>{t.offering.change}</Button>{/if}
  </div>
  <dl class="flex flex-col gap-3">
    {#each week as number (number.label)}
      <div class="flex min-h-10 items-center gap-3">
        <dt class="min-w-0 flex-1 truncate">{number.label}</dt>
        <dd class="flex-none font-semibold tabular-nums">{standing(number)}</dd>
      </div>
    {/each}
  </dl>
</section>
