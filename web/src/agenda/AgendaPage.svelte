<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { choosable } from '../lib/agents'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { startOfDay } from '../lib/format'
  import { dateOf } from '../lib/page-format'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import { APPS, LINK_ID } from '../lib/route'
  import { remembered } from '../lib/storage'
  import LinkCalendar from '../linking/LinkCalendar.svelte'
  import LinkedOffers from '../linking/LinkedOffers.svelte'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import Calendars from './Calendars.svelte'
  import DayList from './DayList.svelte'
  import EventCard from './EventCard.svelte'
  import EventDialog from './EventDialog.svelte'
  import Proposal from './Proposal.svelte'
  import Week from './Week.svelte'
  import { weekTitle } from './when'
  import { calendarTone, entriesOf, mondayOf, proposalOf, weekDays, type Entry } from './week'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  /** The calendars this device does not show. */
  const HIDDEN = 'anarchy.hidden-calendars'
  const OURS = 'ours'

  const app = useApp()
  const changing = new Asking()

  // Derived, so that only another revision asks again.
  const calendarRev = $derived(workspace.calendarRev)
  const itemsRev = $derived(workspace.itemsRev)
  const linked = $derived(app.linked.calendar)

  let weeks = $state(0)
  const monday = $derived(mondayOf(roughNow(), weeks))
  const days = $derived(weekDays(monday))
  /** The day the list of a phone begins at: today, or the Monday of another week. */
  let from = $state<number>()
  const listedFrom = $derived(from !== undefined && days.includes(from) ? from : weeks === 0 ? startOfDay(roughNow()) : monday)

  const calendars = latest(() => {
    void calendarRev
    return linked ? () => app.ask({ type: 'calendars' }) : undefined
  })
  const answer = latest(() => {
    void calendarRev
    void itemsRev
    if (!linked) return undefined
    const [first, last] = [dateOf(days[0]!), dateOf(days[6]!)]
    return () => app.ask({ type: 'agenda', from: first, to: last })
  })

  const hidden = new SvelteSet<string>(readHidden())
  const list = $derived(calendars.value ?? [])
  const toneOf = (id: string) => calendarTone(Math.max(0, list.findIndex((one) => one.id === id)))
  const entries = $derived(answer.value ? entriesOf(answer.value, toneOf, hidden, !hidden.has(OURS)) : [])

  const proposals = $derived(
    workspace.requests.flatMap((request) => {
      const proposed = request.approval.target === 'calendar_put' && !request.approval.answer ? proposalOf(request.approval.command) : undefined
      return proposed ? [{ request, proposed }] : []
    }),
  )

  let chosenId = $state<string>()
  /** On a wide screen, the next one to come is shown until another is chosen. */
  const chosen = $derived(entries.find((one) => one.id === chosenId) ?? (narrow.current ? undefined : entries.find((one) => !one.allDay && one.startAt >= roughNow())))
  /** `null` is something new. */
  let writing = $state.raw<Entry | null>()
  let removing = $state.raw<Entry>()
  /** A calendar was just linked, and what bots can do with it is offered this once. */
  let offering = $state(false)

  const canChange = (entry: Entry) => app.participates && (entry.item !== undefined || entry.event?.editable === true)
  const linking = $derived(app.route.page === 'agenda' && app.route.id === LINK_ID)

  function readHidden(): string[] {
    return JSON.parse(remembered.read(HIDDEN) ?? '[]') as string[]
  }

  function show(id: string, shown: boolean) {
    if (shown) hidden.delete(id)
    else hidden.add(id)
    remembered.write(HIDDEN, JSON.stringify([...hidden]))
  }

  async function remove(entry: Entry) {
    removing = undefined
    const question = entry.item ? { type: 'removeItem' as const, id: entry.item.id } : { type: 'putEvent' as const, event: { id: entry.event!.id, remove: true } }
    await changing.run(() => app.ask(question))
  }

  /** Opening an appointment answers the offer too. */
  function open(id: string) {
    offering = false
    chosenId = id
  }

  function turn(by: number) {
    weeks += by
    from = undefined
  }
</script>

{#snippet card(entry: Entry)}
  {const change = $derived(canChange(entry))}
  <EventCard {entry} onchange={change ? () => (writing = entry) : undefined} onremove={change ? () => (removing = entry) : undefined} />
{/snippet}

{#snippet failures()}
  {#if answer.failure || changing.failure}<Alert>{answer.failure ?? changing.failure}</Alert>{/if}
{/snippet}

{#snippet actions()}
  {#if narrow.current}
    {#if app.participates}<IconButton icon="plus" label={t.agendaPage.add} size={44} look="strong" onclick={() => (writing = null)} />{/if}
  {:else}
    <div class="flex items-center gap-3">
      <IconButton icon="chevronLeft" label={t.agendaPage.previous} size={44} look="outline" onclick={() => turn(-1)} />
      <span class="text-15 font-semibold" aria-live="polite">{weekTitle(days[0]!, days[6]!)}</span>
      <IconButton icon={more.chevronRight} label={t.agendaPage.next} size={44} look="outline" onclick={() => turn(1)} />
      {#if app.participates && !wide.current}
        <IconButton icon="plus" label={t.agendaPage.add} size={44} look="strong" onclick={() => (writing = null)} />
      {:else if app.participates}
        <Button look="strong" class="flex h-11 items-center gap-2 px-4.5" onclick={() => (writing = null)}><Icon name="plus" size={16} />{t.agendaPage.add}</Button>
      {/if}
    </div>
  {/if}
{/snippet}

{#if linking || !linked}
  <!-- Without a bot there is nobody to do any of it. -->
  <LinkCalendar calendars={list} onlinked={() => (offering = choosable(workspace.agents).length > 0)} />
{:else if narrow.current && offering}
  <LinkedOffers app="agenda" {workspace} ondone={() => (offering = false)} />
{:else if narrow.current}
  <SectionPage app="agenda" back={APPS} aside={actions}>
    <div class="flex flex-col gap-3.5">
      {@render failures()}
      <DayList {days} {entries} from={listedFrom} onfrom={(day) => (from = day)} onchoose={(id) => (chosenId = id)} onweek={turn}>
        {#each proposals as { request, proposed } (request.approval.id)}<Proposal {request} {proposed} />{/each}
      </DayList>
      <Calendars calendars={list} {hidden} ours={OURS} onshow={show} />
    </div>
  </SectionPage>
{:else}
  <SectionPage app="agenda" note={wide.current ? undefined : ''} aside={actions} close>
    <div class="flex h-full flex-col gap-2">
      {@render failures()}
      <Week {days} {entries} proposals={proposals.map((one) => one.proposed)} chosen={chosenId} onchoose={open} />
    </div>
  </SectionPage>
  {#if offering}
    <LinkedOffers app="agenda" {workspace} class="w-72 wide:w-90" ondone={() => (offering = false)} />
  {:else}
    <aside class="flex min-h-0 w-72 flex-none flex-col gap-3 overflow-y-auto wide:w-90" aria-label={t.agendaPage.details}>
      {#each proposals as { request, proposed } (request.approval.id)}<Proposal {request} {proposed} />{/each}
      {#if chosen}
        <div class="flex-none rounded-[24px] surface p-4.5">{@render card(chosen)}</div>
      {/if}
      <span class="flex-1"></span>
      <Calendars calendars={list} {hidden} ours={OURS} onshow={show} />
    </aside>
  {/if}
{/if}

{#if narrow.current && chosen}
  <Modal labelledby="chosen-title" onclose={() => (chosenId = undefined)}>
    <div class="flex flex-col gap-2 overflow-y-auto p-5">
      <div class="flex items-center gap-2">
        <h2 class="sr-only" id="chosen-title">{t.agendaPage.details}</h2>
        <span class="flex-1"></span>
        <IconButton icon="x" label={t.close} size={44} onclick={() => (chosenId = undefined)} />
      </div>
      {@render card(chosen)}
    </div>
  </Modal>
{/if}

{#if writing !== undefined}
  <EventDialog calendars={list} entry={writing ?? undefined} day={dateOf(listedFrom)} onclose={() => (writing = undefined)} />
{/if}

{#if removing}
  {const entry = $derived(removing)}
  <Confirm
    icon="trash"
    title={t.agendaPage.removeTitle(entry.title)}
    text={t.agendaPage.removeText}
    confirmLabel={t.agendaPage.removeConfirm}
    onconfirm={() => void remove(entry)}
    oncancel={() => (removing = undefined)}
  />
{/if}
