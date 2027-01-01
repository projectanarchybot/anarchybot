<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AccountServer, AccountServers, MovePlan, MoveTarget } from '../lib/protocol'
  import TypedAgain from '../settings/TypedAgain.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import PlaceRow from './PlaceRow.svelte'

  /** Where to move everything to: the servers of the account that are on, chosen by name. */
  type Props = { here: string; servers: AccountServer[]; onclose: () => void; onmoving: (told: AccountServers) => void }
  let { here, servers, onclose, onmoving }: Props = $props()

  const app = useApp()
  const looking = new Asking()
  const moving = new Asking()

  let chosen = $state.raw(untrack(() => servers[0]))
  let choosing = $state(false)
  let target = $state.raw<MoveTarget>()
  let replace = $state(false)
  let plan = $state.raw<MovePlan>()

  // What is not carried is the same as in the file of a move.
  onMount(() => void app.ask({ type: 'exportPlan' }).then((told) => (plan = told), () => {}))

  function look(server: AccountServer) {
    chosen = server
    choosing = false
    target = undefined
    replace = false
    void looking.inTurn(server.name, async () => {
      const told = await app.ask({ type: 'moveTarget', server: server.name })
      // Another may have been chosen while this one answered.
      if (chosen?.name === server.name) target = told
    })
  }
  onMount(() => {
    if (chosen) look(chosen)
  })

  // A server in use is asked about with the box, and any other trouble stops the move.
  const trouble = $derived(target?.problem === 'notEmpty' ? undefined : target?.problem)
  const ready = $derived(target !== undefined && !trouble && (target.empty || replace))

  async function move() {
    const server = chosen?.name
    if (!ready || !server) return
    const done = await moving.run(async () => onmoving(await app.ask({ type: 'moveTo', server, replace })))
    if (done) onclose()
  }
</script>

{#snippet tile()}<IconTile icon={more.server} tone="orange" />{/snippet}

<Dialog title={t.servers.move} submitLabel={ready ? t.servers.moveNow : undefined} busy={moving.busy} {onclose} onsubmit={() => void move()}>
  <div class="flex flex-col gap-4 text-13">
    {#if !chosen}
      <p>{t.servers.noneToMove}</p>
    {:else}
      <ul class="flex flex-col gap-3">
        <PlaceRow title="{t.servers.from}: {here}" detail={target ? t.servers.size(fileSize(target.bytes)) : location.host}>
          {#snippet start()}{@render tile()}{/snippet}
        </PlaceRow>
        <PlaceRow title="{t.servers.to}: {chosen.label}" detail={target ? (target.empty ? t.servers.emptyThere : t.servers.usedThere)(fileSize(target.free)) : chosen.name}>
          {#snippet start()}{@render tile()}{/snippet}
          {#snippet end()}
            {#if servers.length > 1}
              <Button class="h-11 px-4" aria-label={t.servers.other} aria-expanded={choosing} onclick={() => (choosing = !choosing)}>{t.servers.moveNow}</Button>
            {/if}
          {/snippet}
        </PlaceRow>
      </ul>
      {#if choosing}
        <ul class="flex flex-col gap-2" aria-label={t.servers.other}>
          {#each servers.filter((server) => server.name !== chosen?.name) as server (server.name)}
            <PlaceRow title={server.label} detail={server.name} onopen={() => look(server)}>
              {#snippet start()}{@render tile()}{/snippet}
            </PlaceRow>
          {/each}
        </ul>
      {/if}
      {#if target && !target.empty && !trouble}
        <CheckRow name={t.servers.replace} bind:checked={replace} />
      {/if}
      {#if trouble}<Alert>{t.servers.problem[trouble]}</Alert>{/if}
      <p>{t.servers.moveHow}</p>
      {#if plan}<TypedAgain again={plan.typedAgain} />{/if}
    {/if}
    {#if looking.failure}<Alert>{looking.failure}</Alert>{/if}
    {#if moving.failure}<Alert>{moving.failure}</Alert>{/if}
  </div>
</Dialog>
