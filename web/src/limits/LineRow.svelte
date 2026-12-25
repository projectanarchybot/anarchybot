<script module lang="ts">
  /** Whose line takes the focus back once the list is in its new order. */
  let moving: string | undefined
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { narrow, touch } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { usd } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AccountLimit } from '../lib/protocol'
  import { engineNames } from '../lib/texts'
  import { movesOf, positionOf, say, wire, type Place } from '../shell/arranging'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import RowMenu from '../ui/RowMenu.svelte'
  import { INKS, isPaid, leftOf, nameOf, stopping, toneOf } from './limits'
  import { inShort } from './when'

  type Props = {
    account: AccountLimit
    /** Its place in the order, counted on through both tools. */
    number: number
    onopen: () => void
    onuse: (id: string) => void
    /** Ahead of which of its tool it goes; absent, to the end. */
    onmove: (id: string, before: string | undefined) => void
    onchange: (id: string) => void
  }
  let { account, number, onopen, onuse, onmove, onchange }: Props = $props()

  const engine = $derived(account.engine!)
  const shown = $derived(stopping(account))
  /** The window that renews last says when the account is whole again. */
  const last = $derived(shown.at(-1))
  let row = $state<HTMLLIElement>()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let items = $state.raw<{ name: string; chosen: () => void }[]>([])

  function move(to: Place): void {
    const { start } = row!.parentElement as HTMLOListElement
    say(`${nameOf(account)}: ${t.adjust.inList(start + positionOf(row!, to) - 1)}`)
    moving = account.id
    onmove(account.id, to.before)
  }

  function fill(): void {
    const moves = movesOf(`account-${engine}`, row!)
    const usable = account.state !== 'signedOut' && account.state !== 'limited'
    items = [
      ...(usable ? [{ name: t.limits.useNow, chosen: () => onuse(account.id) }] : []),
      ...[
        { name: t.board.up, to: moves.up },
        { name: t.board.down, to: moves.down },
      ].flatMap(({ name, to }) => (to ? [{ name, chosen: () => move(to) }] : [])),
      ...(account.included ? [] : [{ name: t.limits.change, chosen: () => onchange(account.id) }]),
    ]
  }

  $effect(() =>
    wire({
      kind: `account-${engine}`,
      row: row!,
      drags: !(touch.current && narrow.current),
      open: (how) => menu?.open(how === 'keys'),
      moved: move,
    }),
  )

  $effect(() => {
    void number
    if (moving !== account.id) return
    moving = undefined
    void tick().then(() => row?.querySelector<HTMLElement>('[popovertarget]')?.focus())
  })
</script>

<li bind:this={row} data-arrange={account.id} class="relative flex min-h-14 items-center gap-1 max-mid:py-1">
  <button type="button" data-line class="flex min-h-14 min-w-0 flex-1 items-center gap-3 rounded-[14px] px-2 text-left" onclick={onopen}>
    <span class="w-4 flex-none text-center text-13 font-semibold text-muted tabular-nums">{number}</span>
    <BrandMark src={markOf(engine)} size={24} />
    <span class="flex min-w-0 flex-1 items-center gap-3 max-mid:flex-col max-mid:items-start max-mid:gap-0">
      <span class="min-w-0 flex-1 truncate font-medium max-mid:w-full max-mid:flex-none"><span class="sr-only">{engineNames[engine]}, </span>{nameOf(account)}</span>
      <span class="flex flex-none items-center gap-3 text-13 whitespace-nowrap tabular-nums max-mid:w-full max-mid:flex-wrap max-mid:gap-y-0">
        {#if account.state === 'signedOut'}
          <span class="text-muted">{t.accounts.noLogin}</span>
        {:else if isPaid(account)}
          <span class="font-semibold">{account.spentUsd === undefined ? '—' : usd(account.spentUsd, account.estimated)}</span>
        {:else}
          {#each shown as window (window.minutes)}
            {const left = $derived(leftOf(window))}
            {const tone = $derived(toneOf(window))}
            <span class="w-18 text-muted max-mid:w-auto">
              {window.minutes === undefined ? t.limits.window : t.limits.short(window.minutes)}
              <span class={['font-semibold', tone === 'green' ? 'text-ink' : INKS[tone]]}>{left === undefined ? '—' : `${left}%`}</span>
            </span>
          {:else}
            <span class="text-muted">—</span>
          {/each}
          {#if last}
            <span class={['w-26 truncate max-mid:w-auto', last.runsOutAt === undefined ? 'text-muted' : INKS.orange]}>{inShort(last, now())}</span>
          {/if}
        {/if}
      </span>
    </span>
  </button>
  <RowMenu bind:this={menu} label={t.limits.options(`${engineNames[engine]}, ${nameOf(account)}`)} {items} onopen={fill} stays={touch.current} />
</li>
