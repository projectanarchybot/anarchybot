<script lang="ts">
  import { onMount } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { backAt } from './when'
  import { comingAt, monthName, usd } from '../lib/format'
  import { newId, USAGE } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { engineNames } from '../lib/texts'
  import type { AccountLimit } from '../lib/protocol'
  import AccountEditor from '../settings/AccountEditor.svelte'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt, markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import AccountDetails from './AccountDetails.svelte'
  import LineRow from './LineRow.svelte'
  import { isPaid, linesOf, nameOf, nextOf } from './limits'
  import NowCard from './NowCard.svelte'

  /** A window over the page where there is room, a screen of its own on a phone. */
  type Props = { dialog?: boolean }
  let { dialog = false }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const choosing = new Asking()
  const titleId = $props.id()

  /** When the last answer came. */
  let answeredAt = $state<number>()
  /** The id of the account on the dialog of accounts, which may be one still to be made. */
  let editing = $state<string>()
  /** The id of the account whose details are open. */
  let opened = $state<string>()

  async function read() {
    await app.askLimits()
    answeredAt = Date.now()
  }
  // Asked when opened and on refresh, never by a loop.
  const refresh = () => void asking.run(read)

  /** What a change of the accounts asks of the server, and what it then says of their limits. */
  function change(what: unknown, asked: () => Promise<unknown>) {
    // What was being read when it changed is already old, and is read again.
    void choosing.inTurn(what, asked).then(() => asking.inTurn(what, read))
  }
  const use = (id: string) => {
    opened = undefined
    change(id, () => app.change({ type: 'useAccount', id }))
  }
  const move = (id: string, before: string | undefined) => change([id, before], () => app.change({ type: 'moveAccount', id, before }))
  function edit(id: string) {
    opened = undefined
    editing = id
  }
  const goOnByKey = (autoSwitch: boolean) =>
    change(autoSwitch, () => app.change({ type: 'setAccountChoices', autoWait: app.settings!.choices.autoWait, autoSwitch }))

  onMount(() => {
    refresh()
    // What the dialog of a new account asks about. A refusal is already logged by the connection.
    void app.change({ type: 'settings' }).catch(() => {})
  })

  const seen = $derived.by(() => {
    if (answeredAt === undefined) return ''
    return now() - answeredAt < 60_000 ? t.limits.seenNow : t.limits.seen(comingAt(answeredAt, now()))
  })
  const failure = $derived(asking.failure ?? choosing.failure)
  const lines = $derived(linesOf(app.limits ?? []))
  /** The list of each tool, numbered on from the one before. */
  const queues = $derived.by(() => {
    let first = 1
    return (['claude', 'codex'] as const).flatMap((engine) => {
      const accounts = lines.then.filter((one) => one.engine === engine)
      const queue = { engine, accounts, first }
      first += accounts.length
      return accounts.length > 0 ? [queue] : []
    })
  })
  /** Keys of the tools, which may go on by themselves at a limit. */
  const keys = $derived((app.limits ?? []).filter((one) => one.engine && !one.included && isPaid(one)))
  const spentByKeys = $derived(keys.reduce((sum, one) => sum + (one.spentUsd ?? 0), 0))
  const detailed = $derived(app.limits?.find((one) => one.id === opened))
</script>

{#snippet title()}
  <div class="min-w-0 flex-1">
    <h2 class={dialog ? 'text-22 font-semibold' : 'text-18 font-semibold'} id={titleId}>{t.limits.title}</h2>
    <p class="text-13 leading-[18px] text-muted" role="status">{seen}</p>
  </div>
{/snippet}

{#snippet again()}
  <IconButton icon={more.refresh} label={t.limits.refresh} look={dialog ? 'field' : 'bare'} size={44} onclick={refresh} />
{/snippet}

{#snippet heading(title: string, note: string)}
  <h3 class="flex items-baseline gap-2 pt-1">
    <span class="font-semibold">{title}</span><span class="text-13 font-normal text-muted">{note}</span>
  </h3>
{/snippet}

{#snippet money(account: AccountLimit)}
  {#if account.spentUsd !== undefined}{usd(account.spentUsd, account.estimated)} {t.limits.inMonth(monthName(now()))}{:else}{t.limits.spentUnknown}{/if}
{/snippet}

{#snippet body()}
  {#if failure}<Alert>{failure}</Alert>{/if}
  {#if app.limits}
    {@render heading(t.limits.now, t.limits.nowNote)}
    <ul class={['grid items-start', dialog ? 'grid-cols-2 gap-3' : 'gap-3']}>
      {#each lines.now as account (account.id)}
        <li>
          <NowCard {account} next={nextOf(app.limits, account.engine!)} onopen={() => (opened = account.id)} onuse={use} />
        </li>
      {/each}
    </ul>
    {#if queues.length > 0}
      {@render heading(t.limits.then, narrow.current ? t.limits.thenNote : `${t.limits.thenNote}; ${t.limits.thenDrag}`)}
      {#each queues as queue (queue.engine)}
        <ol class="flex flex-col" start={queue.first} aria-label={t.limits.partOf(engineNames[queue.engine])}>
          {#each queue.accounts as account, index (account.id)}
            <LineRow {account} number={queue.first + index} onopen={() => (opened = account.id)} onuse={use} onmove={move} onchange={edit} />
          {/each}
        </ol>
      {/each}
    {/if}
    {#if lines.resting.length > 0}
      {@render heading(t.limits.resting, t.limits.restingNote)}
      <ul class="grid grid-cols-2 gap-2.5 max-mid:grid-cols-1">
        {#each lines.resting as account (account.id)}
          {const until = $derived(account.state === 'limited' ? account.until : undefined)}
          <li>
            <button type="button" class="flex min-h-12 w-full items-center gap-2.5 rounded-[14px] bg-field px-3 text-left" onclick={() => (opened = account.id)}>
              <BrandMark src={markOf(account.engine!)} size={24} />
              <span class="min-w-0 flex-1 truncate font-medium"><span class="sr-only">{engineNames[account.engine!]}, </span>{nameOf(account)}</span>
              <span class="flex flex-none items-center gap-1.5 text-13 font-semibold text-red-ink tabular-nums">
                <Icon name="clock" size={14} />{until === undefined ? t.limits.atLimit : backAt(until, now())}
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    {#each lines.services as service (service.id)}
      <section aria-label={service.name}>
        <h3>
          <button type="button" class="flex min-h-12 w-full items-center gap-3 text-left" onclick={() => (opened = service.id)}>
            <BrandMark src={service.address ? markAt(service.address) : undefined} other={{ icon: more.key, tone: 'violet' }} size={28} />
            <span class="min-w-0 flex-1 truncate font-medium">{service.name}</span>
            <span class="flex-none text-13 font-semibold tabular-nums">{@render money(service)}</span>
          </button>
        </h3>
      </section>
    {/each}
    {#if keys.length > 0 && app.settings}
      <SwitchLine
        name={t.limits.goOnByKey}
        help="{t.limits.goOnByKeyNote}. {usd(spentByKeys)} {t.limits.inMonth(monthName(now()))}"
        get={() => app.settings!.choices.autoSwitch}
        set={goOnByKey}
      />
    {/if}
  {:else if !failure}
    <Spinner label={t.limits.loading} />
  {/if}
{/snippet}

{#snippet add(size: string)}
  {#if app.settings}
    <Button class="flex items-center justify-center gap-2 px-4.5 {size}" onclick={() => (editing = newId())}>
      <Icon name="plus" size={16} />{t.accounts.add}
    </Button>
  {/if}
{/snippet}

{#if dialog}
  <Modal labelledby={titleId} width={640} placement="tall" onclose={() => (app.limitsShown = false)}>
    <header class="flex flex-none items-center gap-2 px-7 pt-6 pb-4">
      {@render title()}
      {@render again()}
      <IconButton icon="x" label={t.close} look="field" size={44} onclick={() => (app.limitsShown = false)} />
    </header>
    <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-7">{@render body()}</div>
    <footer class="flex flex-none justify-end px-7 pt-4 pb-6">
      {@render add('h-11')}
    </footer>
  </Modal>
{:else}
  <main class="flex min-h-0 min-w-0 flex-1 flex-col mid:rounded-[24px] mid:surface">
    <header class="flex h-16 flex-none items-center gap-2 px-3">
      <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={USAGE} />
      {@render title()}
      {@render again()}
    </header>
    <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 pt-1.5 pb-6">
      {@render body()}
      {@render add('h-12 w-full flex-none')}
    </div>
  </main>
{/if}

{#if detailed}
  <AccountDetails account={detailed} onclose={() => (opened = undefined)} onuse={use} onchange={edit} />
{/if}

{#if app.settings}
  <AccountEditor settings={app.settings} bind:id={editing} onclose={refresh} />
{/if}
