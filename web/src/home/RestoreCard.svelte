<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { CopiesThere, Restore } from '../lib/protocol'
  import { SETTINGS } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** How often it is asked how bringing one back goes. */
  const AGAIN = 2_000

  const app = useApp()
  const asking = new Asking()
  const words = t.restore

  let restore = $state.raw<Restore>()
  let open = $state(false)
  let there = $state.raw<CopiesThere>()
  let chosen = $state('')
  const picked = $derived(there?.copies.find((copy) => copy.server === chosen))

  const tell = (question: { type: 'restoreState' } | { type: 'stopRestore' }) =>
    asking.run(async () => (restore = (await app.ask(question)).restore))

  // It goes on with no window open: coming back shows where it is.
  onMount(() => void tell({ type: 'restoreState' }))

  $effect(() => {
    if (restore?.step !== 'waits' && restore?.step !== 'bringing') return
    // Asked again even when the last asking did not get there.
    const again = setInterval(() => void tell({ type: 'restoreState' }), AGAIN)
    return () => clearInterval(again)
  })

  async function look() {
    open = true
    there = undefined
    await asking.run(async () => {
      there = await app.ask({ type: 'lookForCopies' })
      chosen = there.copies[0]?.server ?? ''
    })
  }

  async function bring(server: string, keeper: string) {
    await asking.run(async () => {
      restore = (await app.ask({ type: 'restoreCopy', server })).restore
      open = false
    })
    // What the person can do about it differs from what this word says elsewhere.
    if (asking.reason === 'busy') asking.failure = words.busy(keeper)
  }
</script>

{#snippet openAt(keeper: string, url: string)}
  <a class="flex h-11 items-center self-start rounded-full bg-strong px-4.5 font-medium text-on-strong" href={url} target="_blank" rel="noopener">{words.openIt(keeper)}</a>
{/snippet}

<!-- On a server with no bot yet: starting over is above, and here is what another server keeps. -->
<section class="flex flex-none flex-col items-start gap-3 rounded-3xl surface p-4" aria-label={words.open}>
  {#if asking.failure && !open}<Alert>{asking.failure}</Alert>{/if}
  {#if !restore}
    <p class="text-13 text-muted">{words.about}</p>
    <Button class="h-11 px-4.5" onclick={() => void look()}>{words.open}</Button>
  {:else}
    <div class="flex flex-col gap-2" role="status">
      {#if restore.step === 'waits'}
        <p class="font-medium">{words.waiting(restore.keeper)}</p>
      {:else if restore.step === 'bringing'}
        <Spinner label={words.bringing} />
        {#if restore.total > 0}<p class="text-13 text-muted tabular-nums">{words.parts(restore.done, restore.total)}</p>{/if}
      {:else if restore.step === 'restarting'}
        <Spinner label={words.restarting} />
      {:else}
        <Alert>{words.failed[restore.failed ?? 'damaged']}</Alert>
      {/if}
    </div>
    {#if restore.step !== 'restarting'}
      <div class="flex flex-wrap gap-2">
        {#if restore.step === 'waits'}
          {@render openAt(restore.keeper, restore.url)}
        {:else if restore.step === 'failed'}
          {@const { server, keeper } = restore}
          <Button look="strong" class="h-11 px-4.5" aria-busy={asking.busy} onclick={() => void bring(server, keeper)}>{words.retry}</Button>
        {/if}
        <Button look="quiet" class="h-11 px-4.5" onclick={() => void tell({ type: 'stopRestore' })}>{t.cancel}</Button>
      </div>
    {/if}
  {/if}
</section>

{#if open}
  <Dialog
    title={words.open}
    submitLabel={picked ? words.confirm : undefined}
    busy={asking.busy}
    onclose={() => (open = false)}
    onsubmit={() => picked && void bring(picked.server, picked.keeper)}
  >
    <div class="flex flex-col gap-4">
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      {#if picked}
        <Field label={words.which}>
          {#snippet children(field)}
            <Select class="w-full" value={chosen} onchoose={(server) => (chosen = server)} {...field}>
              {#each there!.copies as copy (copy.server)}
                <option value={copy.server}>{copy.label}, {dayOf(copy.at, now())}, {timeOfDay(copy.at)}</option>
              {/each}
            </Select>
          {/snippet}
        </Field>
        <p class="text-13 text-muted">{words.keptBy(picked.keeper)}</p>
        <p class="text-13 text-muted">{words.after}</p>
      {:else if there && there.closed.length === 0}
        <p>{words.none}</p>
      {:else if asking.busy}
        <Spinner label={words.looking} />
      {/if}
      {#each there?.closed ?? [] as closed (closed.server)}
        <p class="text-13 text-muted">{words.closed(closed.keeper)}</p>
        {@render openAt(closed.keeper, new URL(`${SETTINGS}/backup`, closed.url).href)}
      {/each}
      {#if there && there.silent.length > 0}<p class="text-13 text-muted">{words.silent(there.silent.join(', '))}</p>{/if}
      {#if !asking.busy && !picked}
        <Button class="h-11 self-start px-4" onclick={() => void look()}>{words.again}</Button>
      {/if}
    </div>
  </Dialog>
{/if}
