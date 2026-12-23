<script lang="ts">
  import { usd } from '../lib/format'
  import { shortDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'

  type Props = {
    days: number[]
    /** The first day of the month drawn. */
    first: Date
    /** The day of the month that today is, when it is in it. */
    today?: number
    estimated?: boolean
    /** What is said under the bars while no day is being looked at. Without it, there is a title above. */
    note?: string
  }
  let { days, first, today, estimated, note }: Props = $props()

  let pointed = $state<number>()
  let chosen = $state<number>()

  const last = $derived(days.length - 1)
  const rest = $derived(today === undefined ? last : today - 1)
  const at = $derived(Math.min(pointed ?? chosen ?? rest, last))
  const most = $derived(Math.max(...days))
  const known = $derived(days.slice(0, rest + 1))
  const titled = $derived(note === undefined)

  const dateOf = (index: number) => shortDay(new Date(first.getFullYear(), first.getMonth(), index + 1))
  const amount = (index: number) => usd(days[index] ?? 0, estimated)
  const caption = $derived(
    today !== undefined && at === today - 1 ? t.usagePage.today(today, amount(at)) : t.usagePage.on(dateOf(at), amount(at)),
  )

  function onkeydown(event: KeyboardEvent) {
    const from = chosen ?? rest
    const moves: Record<string, number> = {
      ArrowLeft: from - 1,
      ArrowDown: from - 1,
      ArrowRight: from + 1,
      ArrowUp: from + 1,
      Home: 0,
      End: last,
    }
    const next = moves[event.key]
    if (next === undefined) return
    event.preventDefault()
    chosen = Math.min(last, Math.max(0, next))
  }

  function onpointermove(event: PointerEvent & { currentTarget: HTMLElement }) {
    const { left, width } = event.currentTarget.getBoundingClientRect()
    pointed = Math.min(last, Math.max(0, Math.floor(((event.clientX - left) / width) * days.length)))
  }
</script>

<div class="flex flex-col gap-3.5">
  {#if titled}
    <div class="flex items-center justify-between gap-3">
      <h2 class="text-16 font-semibold">{t.usagePage.byDay}</h2>
      <p class="text-13 text-muted tabular-nums">{caption}</p>
    </div>
  {/if}
  <!-- One control for the whole month: the arrows go from day to day, and each is said as it is reached. -->
  <div
    class={['flex items-end rounded-md', titled ? 'h-40 gap-1.5' : 'h-24 gap-0.5']}
    role="slider"
    tabindex="0"
    aria-label={t.usagePage.byDay}
    aria-valuemin={1}
    aria-valuemax={days.length}
    aria-valuenow={at + 1}
    aria-valuetext={caption}
    {onkeydown}
    {onpointermove}
    onpointerleave={() => (pointed = undefined)}
    onblur={() => (chosen = undefined)}
  >
    {#each days as value, index (index)}
      <span
        class={['flex-1 rounded-t-md', value === 0 ? 'bg-line' : index === at ? 'bg-blue' : 'bg-blue-faded']}
        style:height={value === 0 ? '2px' : `max(4px, ${(value / most) * 100}%)`}
        aria-hidden="true"
      ></span>
    {/each}
  </div>
  {#if titled}
    <div class="flex gap-1.5 text-12 text-muted tabular-nums" aria-hidden="true">
      {#each days as _, index (index)}
        <span class="flex min-w-0 flex-1 justify-center">{index % 7 === 0 && index < last - 3 ? index + 1 : index === last ? index + 1 : ''}</span>
      {/each}
    </div>
  {:else}
    <p class="text-13 text-muted">{pointed === undefined && chosen === undefined ? note : caption}</p>
  {/if}
  <!-- The same numbers, to be read one after the other. -->
  <table class="sr-only">
    <caption>{t.usagePage.byDay}</caption>
    <thead>
      <tr><th scope="col">{t.usagePage.day}</th><th scope="col">{t.usagePage.spentColumn}</th></tr>
    </thead>
    <tbody>
      {#each known as _, index (index)}
        <tr><th scope="row">{dateOf(index)}</th><td>{amount(index)}</td></tr>
      {/each}
    </tbody>
  </table>
</div>
