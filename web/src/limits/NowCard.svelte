<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { comingAt, monthName, usd } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AccountLimit } from '../lib/protocol'
  import { engineNames } from '../lib/texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Tag from '../ui/Tag.svelte'
  import { BARS, INKS, isPaid, leftOf, nameOf, stopping, toneOf, underOf } from './limits'
  import { renews, staleNote, warningOf } from './when'

  /** `next` is the account of the order that may take over while this one is at its limit. */
  type Props = { account: AccountLimit; next: AccountLimit | undefined; onopen: () => void; onuse: (id: string) => void }
  let { account, next, onopen, onuse }: Props = $props()

  const engine = $derived(account.engine!)
  const paid = $derived(isPaid(account))
  const shown = $derived(stopping(account))
  const stale = $derived(staleNote(account, now()))
</script>

<section class="card gap-3! rounded-[22px]!" aria-label="{engineNames[engine]}, {nameOf(account)}">
  <button type="button" class="finger flex min-h-11 min-w-0 items-center gap-3 text-left" onclick={onopen}>
    <BrandMark src={markOf(engine)} size={40} />
    <span class="flex min-w-0 flex-col">
      <span class="truncate text-15 leading-5 font-semibold"><span class="sr-only">{engineNames[engine]}, </span>{nameOf(account)}</span>
      <span class="truncate text-13 leading-[18px] text-muted">{underOf(account)}</span>
    </span>
  </button>
  {#if account.state === 'limited'}
    <div class="flex flex-wrap items-center gap-2">
      <Tag tone="red">
        <Icon name="clock" size={14} />{account.until === undefined ? t.limits.atLimit : t.pill.backAt(comingAt(account.until, now()))}
      </Tag>
      {#if next}
        <Button class="h-11 px-4" onclick={() => onuse(next.id)}>{t.limits.useNamedNow(nameOf(next))}</Button>
      {/if}
    </div>
  {/if}
  {#if stale}<p class="text-13 text-muted">{stale}</p>{/if}
  {#if paid}
    <p class="flex items-end gap-2">
      {#if account.spentUsd !== undefined}
        <span class="text-22 font-semibold tabular-nums">{usd(account.spentUsd, account.estimated)}</span>
        <span class="text-13 leading-6 text-muted">{t.limits.inMonth(monthName(now()))}</span>
      {:else}
        <span class="font-medium">{t.limits.spentUnknown}</span>
      {/if}
    </p>
  {/if}
  {#each shown as window (window.minutes)}
    {const left = $derived(leftOf(window))}
    {const tone = $derived(toneOf(window))}
    {const warning = $derived(warningOf(window, now()))}
    <div class="flex flex-col gap-1.5">
      <p class="flex justify-between gap-3 text-13 leading-[18px]">
        <span class="text-muted">{window.minutes === undefined ? t.limits.window : t.limits.length(window.minutes)}</span>
        <span class={['font-semibold tabular-nums', tone !== 'green' && INKS[tone]]}>
          {#if left === undefined}{t.limits.unknown}{:else}{left}%<span class="sr-only">{` ${t.limits.remaining}`}</span>{/if}
        </span>
      </p>
      <div class="h-2 overflow-hidden rounded-full bg-line" aria-hidden="true">
        <div class="h-full rounded-full" style:width="{left ?? 0}%" style:background={BARS[tone]}></div>
      </div>
      <p class={['text-13 leading-[18px] tabular-nums', warning ? ['font-medium', INKS[tone]] : 'text-muted']}>{warning ?? renews(window, now())}</p>
    </div>
  {:else}
    {#if !paid}
      <p class="text-13 text-muted">{account.state === 'signedOut' ? t.limits.signInToSee : t.limits.nothingKnown}</p>
    {/if}
  {/each}
</section>
