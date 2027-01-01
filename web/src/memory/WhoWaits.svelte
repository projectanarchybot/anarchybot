<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Waiting } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { waitEnds } from '../routines/words'
  import Alert from '../ui/Alert.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'

  /** Who this bot was left to tell, of this person. Nothing is shown while nobody waits. */
  type Props = { agentId: string; revision: string }
  let { agentId, revision }: Props = $props()

  const app = useApp()
  const dropping = new Asking()
  const id = $props.id()

  const loaded = latest(() => {
    const of = agentId
    void revision
    return () => app.ask({ type: 'whoWaits', agentId: of })
  })
  /** What a drop answered with stands until the list is read again. */
  let left = $derived(loaded.value ?? [])
  let doomed = $state.raw<Waiting>()

  function drop(one: Waiting) {
    doomed = undefined
    void dropping.inTurn(one.id, async () => (left = await app.ask({ type: 'whoWaits', agentId, drop: one.id })))
  }
</script>

{#if loaded.failure}<Alert>{loaded.failure}</Alert>{/if}
{#if dropping.failure}<Alert>{dropping.failure}</Alert>{/if}
{#if left.length > 0}
  <section class="flex flex-none flex-col gap-2" aria-labelledby={id}>
    <h2 class="text-16 font-semibold" {id}>{t.whoWaits.title}</h2>
    <ul class="flex flex-col gap-2">
      {#each left as one (one.id)}
        <li class="flex items-start gap-3 rounded-2xl bg-field py-3 pr-2 pl-4">
          <a class="flex min-w-0 flex-1 flex-col gap-1" href={conversationHref(one.conversationId)}>
            <span class="[overflow-wrap:anywhere]"><span class="font-semibold">{one.who}</span>: {one.what}</span>
            <span class="text-13 text-muted [overflow-wrap:anywhere]">{t.whoWaits.way[one.way]}, {waitEnds(one.until, now()).toLowerCase()}</span>
          </a>
          {#if app.participates}<IconButton icon="trash" label={t.whoWaits.remove} onclick={() => (doomed = one)} />{/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if doomed}
  {const one = $derived(doomed)}
  <Confirm icon="trash" title={t.whoWaits.removeTitle} text={`${one.who}: ${one.what}`} confirmLabel={t.remove} onconfirm={() => drop(one)} oncancel={() => (doomed = undefined)} />
{/if}
