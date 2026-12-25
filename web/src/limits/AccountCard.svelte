<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { comingAt, monthName, usd } from '../lib/format'
  import type { AccountLimit } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineNames } from '../lib/texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt, markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Tag from '../ui/Tag.svelte'
  import { isPaid, nameOf, underOf } from './limits'
  import { staleNote } from './when'
  import WindowRow from './WindowRow.svelte'

  type Props = { account: AccountLimit; onuse: (id: string) => void }
  let { account, onuse }: Props = $props()

  const id = $props.id()
  const engine = $derived(account.engine)
  const mark = $derived(engine ? markOf(engine) : account.address && markAt(account.address))
  const title = $derived(engine ? `${engineNames[engine]}, ${nameOf(account)}` : account.name)
  const paid = $derived(isPaid(account))
  const stale = $derived(staleNote(account, now()))
</script>

<section class="card gap-4! rounded-[22px]!" aria-labelledby={id}>
  <div class="flex min-h-11 items-center gap-3">
    <BrandMark src={mark} other={{ icon: more.key, tone: 'violet' }} size={40} />
    <div class="min-w-0 flex-1">
      <h3 class="truncate text-15 leading-5 font-semibold" {id}>{title}</h3>
      <p class="truncate text-13 leading-[18px] text-muted">{underOf(account)}</p>
    </div>
    {#if account.state === 'limited'}
      <Tag tone="red">
        <Icon name="clock" size={14} />{account.until === undefined ? t.limits.atLimit : t.pill.backAt(comingAt(account.until, now()))}
      </Tag>
    {:else if account.inUse}
      <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.accounts.inUse}</Tag>
    {:else if account.state === 'signedOut'}
      <Tag>{t.accounts.noLogin}</Tag>
    {:else if engine}
      <Button class="h-11 px-4" aria-label={`${t.limits.useThis}: ${title}`} onclick={() => onuse(account.id)}>{t.limits.useThis}</Button>
    {/if}
  </div>
  {#if stale}<p class="text-13 text-muted">{stale}</p>{/if}
  {#if paid}
    <div class="flex flex-col gap-1">
      {#if account.spentUsd !== undefined}
        <p class="flex items-end gap-2">
          <span class="text-28 font-semibold tabular-nums">{usd(account.spentUsd, account.estimated)}</span>
          <span class="leading-7 text-muted">{t.limits.inMonth(monthName(now()))}</span>
        </p>
      {:else}
        <p class="font-medium">{t.limits.spentUnknown}</p>
      {/if}
      <p class="text-13 leading-[18px] text-muted">{t.limits.byUse}</p>
    </div>
  {/if}
  {#each account.windows as window (`${window.name} ${window.minutes}`)}
    <WindowRow {window} />
  {:else}
    {#if !paid}
      <p class="text-13 text-muted">{account.state === 'signedOut' ? t.limits.signInToSee : t.limits.nothingKnown}</p>
    {/if}
  {/each}
</section>
