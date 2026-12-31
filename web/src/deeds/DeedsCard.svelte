<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { day, daysBetween, timeOfDay } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Deed } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import { marked } from '../settings/finding.svelte'

  /** What the bots did for the person, with what can be taken back. */
  type Props = { agentId?: string }
  let { agentId }: Props = $props()

  const app = useApp()
  const changing = new Asking()

  let deeds = $state.raw<Deed[]>()
  /** Only those of one bot, only those that come back, or all of them. */
  let kept = $state<{ agentId?: string; undoable?: boolean }>({})

  const load = () => app.ask({ type: 'deeds', agentId }).then((told) => (deeds = told))

  /** The bots whose leave to pay alone was taken back here. */
  let stopped = $state<string[]>([])

  $effect(() => {
    // Asked again as the bots go on working.
    void app.workspace
    load().catch(() => {})
  })

  const shown = $derived(
    (deeds ?? []).filter(
      (deed) => (!kept.agentId || deed.agentId === kept.agentId) && (!kept.undoable || deed.back === 'undo' || deed.back === 'forget'),
    ),
  )

  function dayName(at: number): string {
    const ago = daysBetween(at, now())
    return ago === 0 ? t.deeds.today : ago === 1 ? t.deeds.yesterday : day.format(at)
  }

  /** The days there is something of, with what was done in each. */
  const days = $derived.by(() => {
    const all = new Map<string, Deed[]>()
    for (const deed of shown) {
      const name = dayName(deed.at)
      all.set(name, [...(all.get(name) ?? []), deed])
    }
    return [...all]
  })

  const filters = $derived([
    { name: t.deeds.everything, chosen: () => (kept = {}) },
    { name: t.deeds.undoable, chosen: () => (kept = { undoable: true }) },
    ...(agentId
      ? []
      : [...new Set((deeds ?? []).flatMap((deed) => deed.agentId ?? []))].map((id) => ({
          name: app.agent(id).name,
          chosen: () => (kept = { agentId: id }),
        }))),
  ])

  function said({ kind, title }: Deed): string {
    const named = kind === 'adjusted' ? (t.adjust.names[title] ?? title) : title
    return t.deeds.kinds[kind]?.(named) ?? named
  }

  function under({ agentId, at, cause, kind }: Deed): string {
    // What no bot did is what a visit of help did.
    const by = !agentId ? t.deeds.help : cause === 'yes' || cause === 'routine' ? t.deeds.causes[cause] : undefined
    const off = kind === 'paid' && agentId && stopped.includes(agentId) ? t.payAlone.stopped : undefined
    return [timeOfDay(at), by, off].filter(Boolean).join(', ')
  }

  /** Money paid does not come back: it can be looked at, and the bot stopped from doing it again. */
  function ofPurchase({ agentId, conversationId }: Deed) {
    return [
      ...(conversationId ? [{ name: t.payAlone.view, chosen: () => void (location.hash = conversationHref(conversationId)) }] : []),
      ...(agentId && !stopped.includes(agentId) ? [{ name: t.payAlone.stop, chosen: () => stopPaying(agentId) }] : []),
    ]
  }

  function stopPaying(agentId: string) {
    void changing.inTurn(agentId, async () => {
      await app.ask({ type: 'setPayAlone', agentId })
      stopped = [...stopped, agentId]
    })
  }

  function takeBack(id: string) {
    void changing.inTurn(id, async () => {
      try {
        await app.ask({ type: 'undoDeed', id })
      } finally {
        // What could not be taken back may stand otherwise now.
        await load()
      }
    })
  }
</script>

<section class="card @container flex-none gap-3! rounded-3xl! p-5!" aria-labelledby="deeds-title" tabindex="-1" {@attach marked('feitos')}>
  <div class="flex items-center gap-3">
    <IconTile icon={more.history} tone="violet" />
    <h2 class="flex-1 text-16 font-semibold" id="deeds-title">{t.deeds.title}</h2>
    <RowMenu label={t.deeds.filter} icon={more.funnel} iconSize={17} items={filters} />
  </div>
  {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
  {#each days as [name, done] (name)}
    <h3 class="text-13 font-medium text-muted">{name}</h3>
    <ul class="flex flex-col gap-3">
      {#each done as deed (deed.id)}
        {const words = $derived(said(deed))}
        <li class="flex min-h-14 items-center gap-3" aria-label={words}>
          {#if deed.agentId}
            <Bot agent={app.agent(deed.agentId)} size={36} state="resting" />
          {:else}
            <IconTile icon="users" tone="field" size={36} />
          {/if}
          <div class="min-w-0 flex-1">
            <!-- One line as drawn; where the card is narrower than the drawing, two, so that it can be read. -->
            <p class="line-clamp-2 leading-5 font-semibold @min-[22rem]:line-clamp-1" title={words}>{words}</p>
            <p class="truncate text-13 text-muted">{under(deed)}</p>
          </div>
          {#if deed.kind === 'paid' && app.participates}
            <RowMenu label={words} items={ofPurchase(deed)} />
          {:else if deed.back === 'never'}
            <span class="text-13 text-muted">{t.deeds.noWayBack}</span>
          {:else if deed.back === 'undone'}
            <span class="text-13 text-muted">{t.deeds.undone}</span>
          {:else if app.participates}
            <Button look="quiet" class="h-10 px-2 max-mid:h-11" inert={changing.busy} onclick={() => takeBack(deed.id)}>
              {deed.back === 'forget' ? t.deeds.forget : t.deeds.undo}
            </Button>
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    {#if deeds}<p class="text-13 text-muted">{t.deeds.none}</p>{/if}
  {/each}
</section>
