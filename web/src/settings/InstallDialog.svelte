<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { isCliEngine } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import DoneMark from '../ui/DoneMark.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import Modal from '../ui/Modal.svelte'
  import Segments from '../ui/Segments.svelte'
  import EnterDialog from './EnterDialog.svelte'
  import { tools } from './tools.svelte'

  /** The steps of installing one tool, and after them of signing it in. Claude Code and Codex are signed in to in Accounts. */
  type Props = { id: string; onclose: () => void }
  let { id, onclose }: Props = $props()

  /** The bar has this many pieces, the first half for the download. */
  const PIECES = 40
  const CHECKING = 22

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.otherTools)
  const titleId = $props.id()
  let entering = $state(false)

  const installing = $derived(tools.status?.installing?.id === id ? tools.status.installing : undefined)
  const added = $derived(tools.status?.added.find((tool) => tool.id === id))
  const name = $derived(installing?.name ?? added?.name ?? '')
  const program = $derived(isCliEngine(id))
  const steps = $derived(
    [
      [words.download, installing?.total === undefined ? '' : fileSize(installing.total)],
      [words.check, installing?.step === 'wait' ? t.accounts.waitingBots : words.checkNote],
      [words.signIn, words.signInNote],
    ].slice(0, program ? 2 : 3),
  )
  /** Which step runs: download, check, or signing in once it is there. */
  const step = $derived(installing ? (installing.step === 'download' ? 0 : 1) : 2)
  const lit = $derived.by(() => {
    if (!installing) return PIECES
    if (installing.step !== 'download') return CHECKING
    return installing.total ? Math.round((installing.done / installing.total) * (PIECES / 2)) : 1
  })

  // Once it is there and needs nothing more, there is nothing left to show.
  $effect(() => {
    if (!installing && (program || added?.signedIn)) onclose()
  })

  /** What it says of itself is asked again once the page was used or given up. */
  function entered() {
    entering = false
    void tools.ask(app, { type: 'tools', look: true }).catch(() => {})
  }

  const stop = () => void asking.run(() => tools.ask(app, { type: 'stopInstalling' })).then((ok) => ok && onclose())

  const again = () =>
    void asking.run(async () => {
      await tools.ask(app, { type: 'stopInstalling' })
      await tools.ask(app, { type: added ? 'updateTool' : 'installTool', id })
    })
</script>

{#snippet mark(at: number)}
  {#if at < step}
    <DoneMark />
  {:else if at === step}
    <span class="flex size-6 flex-none items-center justify-center rounded-full border-2 border-blue"><span class="size-2 rounded-full bg-blue"></span></span>
  {:else}
    <span class="size-6 flex-none rounded-full border-[1.5px] border-outline"></span>
  {/if}
{/snippet}

{#if entering}
  <EnterDialog {id} engine="acp" {name} onclose={entered} />
{:else}
  <Modal labelledby={titleId} width={420} {onclose}>
    {#if narrow.current}<GrabHandle />{/if}
    <div class="flex flex-col gap-4 p-6 max-mid:px-5">
      <h2 class="text-20 font-semibold" id={titleId}>{words.installing(name)}</h2>
      <ol class="flex flex-col">
        {#each steps as [title, note], at (at)}
          <li class="flex min-h-13 items-center gap-3" aria-current={at === step ? 'step' : undefined}>
            {@render mark(at)}
            <span class="flex min-w-0 flex-col">
              <span class={at === step ? 'font-semibold' : at < step ? 'font-medium' : 'font-medium text-muted'}>{title}</span>
              {#if note}<span class="text-13 text-muted">{note}</span>{/if}
            </span>
          </li>
        {/each}
      </ol>
      {#if installing?.failed}
        <Alert>{words.failed[installing.failed]}</Alert>
      {:else if installing}
        <div role="progressbar" aria-label={words.installing(name)} aria-valuemin="0" aria-valuemax={PIECES} aria-valuenow={lit}>
          <Segments height="h-3.5" tone="bg-blue" lit={Array.from({ length: PIECES }, (_, at) => at < lit)} />
        </div>
      {/if}
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      <div class="flex justify-end gap-2 pt-1">
        {#if installing?.failed}
          <Button look="quiet" onclick={stop}>{t.close}</Button>
          <Button look="strong" class="h-10 px-4.5" onclick={again}>{words.retry}</Button>
        {:else if installing}
          <Button look="quiet" onclick={stop}>{words.stop}</Button>
        {:else}
          <Button look="quiet" onclick={onclose}>{t.close}</Button>
          {#if added?.signIn}<Button look="strong" class="h-10 px-4.5" onclick={() => (entering = true)}>{words.enter}</Button>{/if}
        {/if}
      </div>
    </div>
  </Modal>
{/if}
