<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { comingAt } from '../lib/format'
  import { newId, USAGE } from '../lib/route'
  import { t } from '../lib/page-texts'
  import AccountEditor from '../settings/AccountEditor.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import AccountCard from './AccountCard.svelte'

  /** A window over the page where there is room, a screen of its own on a phone. */
  type Props = { dialog?: boolean }
  let { dialog = false }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const choosing = new Asking()
  const titleId = $props.id()

  /** When the last answer came. */
  let answeredAt = $state<number>()
  /** The id of the account on the dialog of accounts. */
  let adding = $state<string>()

  // Asked when opened and on refresh, never by a loop.
  const refresh = () =>
    void asking.run(async () => {
      await app.askLimits()
      answeredAt = Date.now()
    })

  function use(id: string) {
    void choosing.run(() => app.change({ type: 'useAccount', id })).then(refresh)
  }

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

{#snippet cards()}
  {#if failure}<Alert>{failure}</Alert>{/if}
  {#if app.limits}
    <ul class={['grid items-start', dialog ? 'grid-cols-2 gap-4' : 'gap-3.5']}>
      {#each app.limits as account (account.id)}
        <li><AccountCard {account} onuse={use} /></li>
      {/each}
    </ul>
  {:else if !failure}
    <Spinner label={t.limits.loading} />
  {/if}
{/snippet}

{#snippet legend()}
  <p class="flex min-w-0 flex-1 items-center gap-2.5 text-13 leading-[18px] text-muted">
    <span class="h-4.5 w-[3px] flex-none rounded-full bg-ink" aria-hidden="true"></span>{t.limits.legend}
  </p>
{/snippet}

{#snippet add(size: string)}
  {#if app.settings}
    <Button class="flex items-center justify-center gap-2 px-4.5 {size}" onclick={() => (adding = newId())}>
      <Icon name="plus" size={16} />{t.accounts.add}
    </Button>
  {/if}
{/snippet}

{#if dialog}
  <Modal labelledby={titleId} width={928} placement="tall" onclose={() => (app.limitsShown = false)}>
    <header class="flex flex-none items-center gap-2 px-7 pt-6 pb-4">
      {@render title()}
      {@render again()}
      <IconButton icon="x" label={t.close} look="field" size={44} onclick={() => (app.limitsShown = false)} />
    </header>
    <div class="min-h-0 flex-1 overflow-y-auto px-7">{@render cards()}</div>
    <footer class="flex flex-none items-center gap-4 px-7 pt-4 pb-6">
      {@render legend()}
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
    <div class="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-4 pt-1.5 pb-6">
      {@render cards()}
      <div class="flex flex-none">{@render legend()}</div>
      {@render add('h-12 w-full flex-none')}
    </div>
  </main>
{/if}

{#if app.settings}
  <AccountEditor settings={app.settings} bind:id={adding} onclose={refresh} />
{/if}
