<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { monthName } from '../lib/format'
  import { amountIn, monthTitle } from '../lib/page-format'
  import { everyItem } from '../lib/everyItem'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Item, Workspace } from '../lib/protocol'
    import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Examples from '../ui/Examples.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import { askHelper, helperOf } from './ask'
  import { categoryOf, lookOfCategory } from './categories'
  import { ago, dayStart, today } from './dates'
  import { dueLabel, moneyOf, textOf, written } from './describe'
  import type { Start } from './ItemForm.svelte'
  import type { KindName } from './kinds'
  import ThingsPage from './ThingsPage.svelte'
  import { namesOf } from './me'
  import { homeCurrency } from './money'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const rev = $derived(workspace.itemsRev)
  /** How many months back the one shown is. */
  let back = $state(0)
  const monthAt = $derived.by(() => {
    const now = new Date(roughNow())
    return new Date(now.getFullYear(), now.getMonth() - back, 1)
  })
  const month = $derived(`${monthAt.getFullYear()}-${String(monthAt.getMonth() + 1).padStart(2, '0')}`)

  const money = latest(() => {
    void rev
    const of = month
    return () => app.ask({ type: 'money', month: of })
  })
  const bills = latest(() => {
    void rev
    return () => everyItem(app, { kind: 'bill', done: false })
  })
  const subscriptions = latest(() => {
    void rev
    return () => everyItem(app, { kind: 'subscription', done: false })
  })

  const months = $derived(money.value?.months ?? [])
  const main = $derived(months[0])
  const paid = $derived(money.value?.subscriptions ?? [])
  const unusedBefore = $derived.by(() => {
    const now = new Date(roughNow())
    return new Date(now.getFullYear(), now.getMonth() - 3, now.getDate()).getTime()
  })
  const unused = $derived((subscriptions.value ?? []).filter((one) => textOf(one, 'used') !== '' && dayStart(textOf(one, 'used')) < unusedBefore))
  let everySubscription = $state(false)
  let everyBill = $state(false)
  const listed = $derived(everySubscription ? (subscriptions.value ?? []) : unused)
  const nothing = $derived(money.value !== undefined && bills.value?.length === 0 && subscriptions.value?.length === 0 && money.value.months.length === 0)

  let writing = $state.raw<{ kinds: KindName[]; item?: Item; start?: Start }>()
  let copied = $state<string>()
  const names = $derived(namesOf(app))
  const helper = $derived(helperOf(app))

  const amountKinds: KindName[] = ['expense', 'bill', 'subscription']
  const add = (kind: KindName = 'expense', start?: Start) => (writing = { kinds: kind === 'expense' ? amountKinds : [kind], start })
  const open = (item: Item) => app.participates && (writing = { kinds: [item.kind as KindName], item })

  async function copy(bill: Item) {
    await navigator.clipboard.writeText(textOf(bill, 'pay_code'))
    copied = bill.id
  }

  const change = (total: number, before: number, currency: string) => {
    if (before === 0) return undefined
    // A round difference is said without cents.
    const amount = amountIn(Math.abs(total - before), currency).replace(/[.,]00(?!\d)/, '')
    const previous = monthName(new Date(monthAt.getFullYear(), monthAt.getMonth() - 1).getTime())
    return total <= before ? { text: t.things.less(amount, previous), good: true } : { text: t.things.more(amount, previous), good: false }
  }

  const nameOfCategory = (written: string) => {
    const known = categoryOf(written)
    return known ? t.things.categories[known] : written || t.things.noCategory
  }

  const whenAdded = (item: Item) => {
    const when = item.day === today() ? t.things.today : ago(dayStart(item.day ?? today()), roughNow())
    // One written, as an older one, says only the day.
    const how = item.data.from === 'photo' ? t.things.fromPhoto : item.data.from === 'voice' ? t.things.fromVoice : undefined
    return [when, how, names.mine(item.madeBy) ? undefined : t.things.by(item.madeBy)].filter(Boolean).join(', ')
  }
</script>

{#snippet monthPicker()}
  <div class="flex items-center gap-0.5">
    <IconButton icon="chevronLeft" label={t.things.previousMonth} size={44} onclick={() => (back += 1)} />
    <!-- On a phone the month is already said above the total. -->
    <span class="font-semibold max-mid:sr-only" aria-live="polite">{monthTitle(monthAt, roughNow())}</span>
    <IconButton icon={more.chevronRight} label={t.things.nextMonth} size={44} disabled={back === 0} onclick={() => (back -= 1)} />
  </div>
{/snippet}

{#snippet total()}
  <div class="flex items-end gap-3 mid:pt-2">
    <div class="min-w-0 flex-1">
      {#if narrow.current}<p class="text-13 text-muted">{monthTitle(monthAt, roughNow())}</p>{/if}
      <p class="text-34 font-semibold tabular-nums mid:text-[40px] mid:leading-12">{written({ cents: main?.total ?? 0, currency: main?.currency ?? homeCurrency() })}</p>
      {#if main}
        {const moved = $derived(change(main.total, main.before, main.currency))}
        {#if moved}<p class={['font-medium', moved.good ? 'text-green-ink' : 'text-orange-ink']}>{moved.text}</p>{/if}
      {/if}
      {#each months.slice(1) as other (other.currency)}<p class="text-15 font-semibold tabular-nums">{written({ cents: other.total, currency: other.currency })}</p>{/each}
    </div>
    {@render monthPicker()}
  </div>
{/snippet}

{#snippet categories()}
  <ul class="flex flex-col gap-0.5 max-mid:rounded-[22px] max-mid:surface max-mid:px-4 max-mid:py-1">
    {#each months as one (one.currency)}
      {#each narrow.current ? one.categories.slice(0, 4) : one.categories as [category, cents] (`${one.currency} ${category}`)}
        {const look = $derived(lookOfCategory(category))}
        <li class="flex items-center gap-3.5 max-mid:h-13 mid:h-14">
          {#if !narrow.current}<IconTile icon={look.icon} tone={look.tone} size={38} />{/if}
          <div class="flex min-w-0 flex-1 flex-col gap-1.5">
            <div class="flex gap-2"><span class="min-w-0 flex-1 truncate font-medium">{nameOfCategory(category)}</span><span class="font-medium tabular-nums">{written({ cents, currency: one.currency })}</span></div>
            <div class="h-1.5 rounded-full bg-line" aria-hidden="true">
              <div class={['h-1.5 rounded-full', { field: 'bg-muted', blue: 'bg-blue', orange: 'bg-orange', violet: 'bg-violet', red: 'bg-red', green: 'bg-green', pink: 'bg-pink', yellow: 'bg-yellow' }[look.tone]]} style:width="{(cents / Math.max(...one.categories.map(([, c]) => c))) * (narrow.current ? 100 : 69)}%"></div>
            </div>
          </div>
        </li>
      {/each}
    {/each}
  </ul>
{/snippet}

{#snippet billRow(bill: Item)}
  {const due = $derived(bill.day ? dueLabel(bill.day, roughNow()) : undefined)}
  {const money = $derived(moneyOf(bill))}
  <li class="flex min-h-15 items-center gap-3">
    <button type="button" class="flex min-h-11 min-w-0 flex-1 flex-col text-left" onclick={() => open(bill)}>
      <span class="truncate font-semibold">{bill.title}</span>
      {#if due}<span class={['text-13', due.late ? 'text-orange-ink' : 'text-muted']}>{due.text}</span>{/if}
    </button>
    {#if money}<span class="font-medium tabular-nums">{written(money)}</span>{/if}
    {#if textOf(bill, 'pay_code')}<IconButton icon={more.copy} label={t.things.copyCode(bill.title)} look="field" size={44} onclick={() => void copy(bill)} />{/if}
  </li>
{/snippet}

{#snippet toPay()}
  {#if bills.value && bills.value.length > 0}
    <section class="flex flex-none flex-col gap-4 max-mid:gap-2 mid:rounded-[24px] mid:surface mid:p-5 mid:pt-6">
      <h2 class="text-16 font-semibold max-mid:text-13 max-mid:font-medium max-mid:text-muted">{t.things.toPay}</h2>
      <ul class="flex flex-col max-mid:rounded-[22px] max-mid:surface max-mid:px-4 max-mid:py-1 mid:gap-3">
        {#each everyBill || !narrow.current ? bills.value : bills.value.slice(0, 2) as bill (bill.id)}{@render billRow(bill)}{/each}
      </ul>
      {#if narrow.current && bills.value.length > 2 && !everyBill}<Button look="quiet" class="h-11 self-start px-1" onclick={() => (everyBill = true)}>{t.things.seeAll(bills.value.length)}</Button>{/if}
      <p class={['text-13 text-muted', narrow.current && !copied && 'sr-only']} role="status">{copied ? t.copied : helper ? t.things.neverPays(helper.name) : t.things.youPay}</p>
    </section>
  {/if}
{/snippet}

{#snippet subscriptionsCard()}
  {#if subscriptions.value && subscriptions.value.length > 0}
    <section class="flex flex-none flex-col gap-4 rounded-[24px] surface p-5 pt-6 max-mid:rounded-[22px]">
      <h2 class="text-16 font-semibold">{t.things.subscriptions}</h2>
      <p>
        {t.things.youPayMonthly(paid.map((one) => written({ cents: one.monthly, currency: one.currency })))}
        {#if unused.length > 0}{t.things.unused(unused.length)}{/if}
      </p>
      <ul>
        {#each listed as one (one.id)}
          {const money = $derived(moneyOf(one))}
          {const used = $derived(textOf(one, 'used'))}
          <li class="flex min-h-13 items-center gap-3">
            <button type="button" class="flex min-h-11 min-w-0 flex-1 flex-col text-left" onclick={() => open(one)}>
              <span class="truncate font-semibold">{one.title}</span>
              {#if unused.includes(one)}<span class="text-13 text-muted">{t.things.unusedSince(monthName(dayStart(used)))}</span>{/if}
            </button>
            {#if money}<span class="font-medium tabular-nums">{written(money)}</span>{/if}
            {#if app.participates && unused.includes(one)}
              <Button class="h-10 px-3.5" aria-label={t.things.cancelNamed(one.title)} onclick={() => askHelper(app, t.things.cancelRequest(one.title, textOf(one, 'how_to_cancel')))}>{t.cancel}</Button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if subscriptions.value.length > unused.length}
        <Button look="quiet" class="h-10 self-start px-px" onclick={() => (everySubscription = !everySubscription)}>
          {everySubscription ? t.things.seeFewer : t.things.seeAll(subscriptions.value.length)}
        </Button>
      {/if}
    </section>
  {/if}
{/snippet}

{#snippet latestSpent()}
  {#if money.value && money.value.last.length > 0}
    <section class="flex flex-col">
      <h2 class="flex h-8 items-center text-16 font-semibold">{t.things.latest}</h2>
      <ul>
        {#each money.value.last as item (item.id)}
          {const spent = $derived(moneyOf(item))}
          <li class="flex min-h-15 items-center gap-3">
            <button type="button" class="flex min-h-11 min-w-0 flex-1 flex-col text-left" onclick={() => open(item)}>
              <span class="truncate font-semibold">{item.title}</span>
              <span class="text-13 text-muted">{whenAdded(item)}</span>
            </button>
            {#if spent}<span class="font-medium tabular-nums">{written(spent)}</span>{/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/snippet}

{#snippet examples()}
  {#if nothing && app.participates && helper}
    <Examples
      label={t.things.examplesTitle}
      examples={t.things.moneyExamples.map((one) => ({ key: one.name, agent: helper, name: one.name, detail: one.detail }))}
      onuse={(key) => {
        const one = t.things.moneyExamples.find((example) => example.name === key)!
        add(one.kind, { title: one.name })
      }}
    />
  {/if}
{/snippet}

<ThingsPage app="dinheiro" add={t.things.kinds.expense.add} onadd={() => add()} besideLabel={t.things.toPay} {writing} onwritten={() => (writing = undefined)}>
  <div class="flex flex-col gap-5.5">
    {#if money.failure ?? bills.failure ?? doing.failure}<Alert>{money.failure ?? bills.failure ?? doing.failure}</Alert>{/if}
    {#if money.value}{@render total()}{/if}
    {@render examples()}
    {#if narrow.current}{@render toPay()}{/if}
    {#if months.length > 0}
      <section class="flex flex-col gap-0.5">
        <h2 class="flex h-8 items-center text-16 font-semibold max-mid:text-13 max-mid:font-medium max-mid:text-muted">{t.things.whereTo}</h2>
        {@render categories()}
      </section>
    {/if}
    {#if narrow.current}{@render subscriptionsCard()}{/if}
    {@render latestSpent()}
  </div>

  {#snippet beside()}
    {@render toPay()}
    {@render subscriptionsCard()}
  {/snippet}
</ThingsPage>

