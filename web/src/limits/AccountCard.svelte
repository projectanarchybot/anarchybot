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
  import WindowRow from './WindowRow.svelte'

  type Props = { account: AccountLimit; onuse: (id: string) => void }
  let { account, onuse }: Props = $props()

  const id = $props.id()
  const engine = $derived(account.engine)
  const ownName = $derived(account.included ? t.accounts.included : account.name || t.accounts.mainName)
  const mark = $derived(engine ? markOf(engine) : account.address && markAt(account.address))
  const title = $derived(engine ? `${engineNames[engine]}, ${ownName}` : account.name)
  /** Charged by use: a key, of its own or of a service. */
  const paid = $derived(!engine || account.keyEnd !== undefined || account.spentUsd !== undefined)
  const under = $derived.by(() => {
    if (account.included) return t.accounts.includedNote
    if (account.keyEnd !== undefined) return t.services.keyEnding(account.keyEnd)
    if (paid) return t.accounts.noKey
    if (account.state === 'signedOut') return t.accounts.noLogin
    return account.plan ? t.limits.plan(account.plan) : t.limits.noPlan
  })
  /** When the latest of what is shown was seen. */
  const seenAt = $derived(Math.max(0, ...account.windows.map((one) => one.seenAt)))
</script>

<section class="card gap-4! rounded-[22px]!" aria-labelledby={id}>
  <div class="flex min-h-11 items-center gap-3">
    <BrandMark src={mark} other={{ icon: more.key, tone: 'violet' }} size={40} />
    <div class="min-w-0 flex-1">
      <h3 class="truncate text-15 leading-5 font-semibold" {id}>{title}</h3>
      <p class="truncate text-13 leading-[18px] text-muted">{under}</p>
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
  {#if account.stale}
    <p class="text-13 text-muted">{seenAt === 0 ? t.limits.noAnswer : t.limits.noAnswerSince(comingAt(seenAt, now()))}</p>
  {/if}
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
