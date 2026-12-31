<script lang="ts">
  import { tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { amountIn, shortDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Leave } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { shows } from './groups'

  /** All that goes without asking, each to be taken back. */
  let { wanted = false }: { wanted?: boolean } = $props()

  const app = useApp()
  const asking = new Asking()
  let leaves = $state.raw<Leave[]>()
  let section = $state<HTMLElement>()

  const load = async () => (leaves = (await app.ask({ type: 'standing' })).leaves)
  void asking.run(load)

  async function takeBack(key?: string) {
    const done = await asking.run(async () => {
      await app.ask({ type: 'takeBack', key })
      await load()
    })
    await tick()
    // The pressed button left with its line.
    if (done && document.activeElement === document.body) section?.focus()
  }

  function said(leave: Leave): string {
    if (leave.kind === 'yes') return leave.what
    if (leave.kind === 'alone') return t.standing.alone
    if (leave.kind === 'area') return t.standing.area(t.trust.areas[leave.area])
    if (leave.kind === 'app') return t.standing.app(leave.name)
    if (leave.kind === 'spends') return t.standing.spends(leave.name, leave.tool)
    if (leave.kind === 'site') return t.standing.site(leave.site)
    return t.standing.pays(t.payAlone.upTo(amountIn(leave.eachLimit, leave.currency), amountIn(leave.dayLimit, leave.currency)))
  }

  function about({ since, uses }: Leave): string {
    if (uses === 0) return t.standing.uses(0)
    return [since === undefined ? undefined : t.standing.since(shortDay(since)), uses === undefined ? undefined : t.standing.uses(uses)].filter(Boolean).join(', ')
  }
</script>

<section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby="standing-title" tabindex="-1" bind:this={section} {@attach shows(wanted)}>
  <div class="flex items-center gap-3">
    <IconTile icon="shield" tone="green" />
    <h2 class="flex-1 text-16 font-semibold" id="standing-title">{t.standing.title}</h2>
  </div>
  {#if asking.failure}
    <Alert>{asking.failure}</Alert>
    {#if !leaves}<Button class="h-11 self-start px-4" onclick={() => void asking.run(load)}>{t.pill.retry}</Button>{/if}
  {/if}
  {#if leaves?.length === 0}
    <p class="text-13 text-muted">{t.standing.none}</p>
  {:else if leaves}
    <ul class="flex flex-col gap-1">
      {#each leaves as leave (leave.key)}
        {const agent = $derived(app.agent(leave.agentId))}
        {const what = $derived(said(leave))}
        <li class="flex min-h-13 items-center gap-3">
          <Bot {agent} size={36} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="sr-only">{agent.name}</span>
            <span class="font-medium [overflow-wrap:anywhere]">{what}</span>
            <span class="text-13 text-muted">{about(leave)}</span>
          </span>
          <Button class="h-11 px-4" aria-label={t.standing.takeBackOf(what)} inert={asking.busy} onclick={() => void takeBack(leave.key)}>{t.standing.takeBack}</Button>
        </li>
      {/each}
    </ul>
    {#if leaves.length > 1}
      <Button look="quiet" class="h-11 self-start px-2" inert={asking.busy} onclick={() => void takeBack()}>{t.standing.takeBackAll}</Button>
    {/if}
  {:else if asking.busy}
    <Spinner label={t.settingsPage.loading} />
  {/if}
</section>
