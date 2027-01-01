<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { plain } from '../lib/mention'
  import { t } from '../lib/page-texts'
  import type { AppChat, Connector, SkillCard, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { APPS, READY, skillHref, storeHref } from '../lib/route'
  import { SUBJECTS as READY_SUBJECTS, type ReadyCardData, type Subject as ReadySubject } from '../ready/catalogue'
  import { may } from '../ready/may'
  import Opened from '../ready/Opened.svelte'
  import ReadyCard from '../ready/ReadyCard.svelte'
  import { Shelf } from '../ready/shelf.svelte'
  import { r } from '../ready/words'
  import SectionPage from '../SectionPage.svelte'
  import ChatBotDialog from '../settings/ChatBotDialog.svelte'
  import { botOf } from '../settings/chats'
  import ConnectorDialog from '../settings/ConnectorDialog.svelte'
  import { SKILL_ICONS } from '../skills/drafts'
  import { keptOf, storeSkills, type StoreSkill } from '../skills/store'
  import StoreSkills from '../skills/StoreSkills.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Tag from '../ui/Tag.svelte'
  import Highlight, { ofTheWeek } from './Highlight.svelte'
  import OwnServices from './OwnServices.svelte'
  import ServiceCard from './ServiceCard.svelte'
  import ServiceDialog from './ServiceDialog.svelte'
  import ServiceHead from './ServiceHead.svelte'
  import ServiceMark from './ServiceMark.svelte'
  import { linkOf, matches, ownOf, servicesOf, standingIn, SUBJECTS, type Service, type Standing, type Subject } from './services'
  import { s } from './words'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const shelf = new Shelf(app, () => workspace)
  let failure = $state<string>()

  /** The services shown on the front of the store, beside those of Brazil. */
  const FRONT = ['notion', 'canva', 'todoist', 'dropbox', 'trello', 'figma']
  const portuguese = t.language.startsWith('pt')

  let query = $state('')
  let chip = $state<'all' | 'linked' | 'brazil' | Subject>('all')
  let subject = $state<'all' | ReadySubject>('all')
  let skills = $state.raw<SkillCard[]>([])
  let ours = $state.raw<StoreSkill[]>([])
  void storeSkills().then((list) => (ours = list))
  /** Those the house made or the bots learned: what came from the store is shown with it. */
  const here = $derived(skills.filter((skill) => !ours.some((one) => keptOf(one, [skill]))))
  let opened = $state.raw<ReadyCardData>()
  /** By its key: a list taken meanwhile says the same service anew. */
  let openedKey = $state<string>()
  /** The bot of a chat being registered or tied. */
  let talking = $state<AppChat>()
  /** A service being added by hand, or by its key. */
  let adding = $state.raw<{ pick?: string; suggested?: { name: string; address: string } }>()

  const view = $derived(app.route.page === 'prontos' ? app.route.view : undefined)

  const connectorsRev = $derived(workspace.connectorsRev)
  const skillsRev = $derived(workspace.skillsRev)

  // What is linked is asked on arriving, and again whenever the server says it changed.
  $effect(() => {
    void connectorsRev
    untrack(
      () =>
        void app.change({ type: 'settings' }).then(
          () => (failure = undefined),
          (error) => (failure = why(error)),
        ),
    )
  })

  $effect(() => {
    void skillsRev
    app.ask({ type: 'skills' }).then(
      (latest) => (skills = latest.skills),
      () => {},
    )
  })

  const connectors = $derived(app.settings?.connectors ?? [])
  const services = $derived(servicesOf(app.settings?.store))
  const openedService = $derived(services.find((one) => one.key === openedKey))
  const links = $derived(new Map(services.map((service) => [service.key, linkOf(service, connectors)])))
  const gone = $derived(new Set(app.settings?.store?.gone))
  const standing = (service: Service): Standing => standingIn(service, app.settings)
  /**
   * What is for who makes programs shows to who sees everything, and what runs on this computer to
   * its owner who does. What left the list is offered to nobody. Once linked, all of them show. A
   * part is shown by its whole.
   */
  const offered = (service: Service) =>
    !gone.has(service.key) && (!service.dev || app.advanced) && (service.enters !== 'local' || (app.advanced && app.owns))
  const visible = $derived(services.filter((service) => !service.part && (links.get(service.key) || offered(service))))
  const own = $derived(ownOf(connectors))
  /** Linked here: what was added by hand is listed with the others added by hand, only once. */
  const linked = $derived(
    visible.filter((service) => {
      const link = links.get(service.key)
      return link ? !own.includes(link) : standing(service) !== 'off'
    }),
  )
  const brazil = $derived(portuguese ? visible.filter((service) => service.brazil) : [])
  const front = $derived(FRONT.flatMap((key) => visible.find((service) => service.key === key) ?? []))
  /** The first of what is linked, shown on the front: services of the store, then those added by hand. */
  const first = $derived([
    ...linked.map((service) => ({ name: service.name, service, on: standing(service) === 'linked' })),
    ...own.map((connector: Connector) => ({ name: connector.name, connector, on: connector.on && !connector.error })),
  ].slice(0, 3))

  /** Only what reads as an offer alone: an automation and a flow are named by what sets them off. */
  const headlines = $derived(shelf.cards.filter((card) => card.bot || card.kind === 'routine'))
  const highlight = $derived(shelf.complete ? ofTheWeek(headlines, Date.now()) : undefined)
  const frontBots = $derived(shelf.cards.filter((card) => card.bot && card !== highlight).slice(0, 3))

  const wanted = $derived(plain(query.trim()))
  const textMatches = (title: string, detail: string) => plain(`${title} ${detail}`).includes(wanted)
  const found = $derived.by(() => {
    if (!wanted) return
    const cards = shelf.cards.filter((card) => textMatches(card.title, card.detail))
    const services = visible.filter((service) => matches(service, wanted))
    const abilities = here.filter((skill) => textMatches(skill.name, skill.about))
    const stored = ours.filter((skill) => textMatches(skill.name, skill.about))
    return { cards, services, abilities, stored, count: cards.length + services.length + abilities.length + stored.length }
  })

  const chips = $derived(
    (['all', 'linked', ...(portuguese ? ['brazil' as const] : []), ...SUBJECTS.filter((one) => visible.some((service) => service.subject === one))] as const).map((value) => ({
      value,
      label: value === 'all' ? s.all : value === 'linked' ? s.linked : value === 'brazil' ? s.brazil : s.subjects[value],
    })),
  )
  const groups = $derived.by(() => {
    if (chip === 'linked') return [{ title: s.linked, list: linked }]
    if (chip === 'brazil') return [{ title: s.brazil, list: brazil }]
    const groups = SUBJECTS.filter((one) => chip === 'all' || chip === one).map((one) => ({ title: s.subjects[one], list: visible.filter((service) => service.subject === one && !service.middle) }))
    // What passes through another company comes last, apart from the rest.
    const middle = chip === 'all' || chip === 'work' ? visible.filter((service) => service.middle) : []
    return [...groups, { title: s.middle, list: middle }]
  })

  const readyOf = (bot: boolean) => shelf.cards.filter((card) => card.bot === bot && (subject === 'all' || card.subject === subject))

  const KINDS = ['all', 'bots', 'services', 'skills', 'routines'] as const
  const go = (kind: (typeof KINDS)[number]) => (location.hash = storeHref(kind === 'all' ? undefined : kind))

  function open(service: Service): void {
    if (service.enters === 'chat') talking = 'discord'
    else openedKey = service.key
  }
  function showLinked(): void {
    chip = 'linked'
    location.hash = storeHref('services')
  }
  const put = $derived(app.participates ? (card: ReadyCardData) => (opened = card) : undefined)

  let wide = $state(0)
  /**
   * How tall a list of services is, told before it is drawn: its title and its lines, all of one height. A guess would
   * have the page move under the finger as each list is drawn.
   */
  function heightOf(services: number): string {
    const columns = Math.max(1, Math.floor((wide + 12) / (260 + 12)))
    return `auto calc(var(--spacing) * ${9 + (3 + 17) * Math.ceil(services / columns)})`
  }
</script>

{#snippet search()}
  <SearchField class="w-75 max-mid:w-full" label={s.search} bind:value={query} />
{/snippet}

{#snippet head(title: string, href?: string)}
  <div class="flex min-h-9 items-center justify-between gap-3">
    <h2 class="text-16 font-semibold">{title}</h2>
    {#if href}<a class="flex h-9 items-center rounded-full px-2 font-medium text-muted max-mid:h-11" {href} aria-label={s.seeAllOf(title)}>{s.seeAll}</a>{/if}
  </div>
{/snippet}

{#snippet tiles(list: Service[])}
  <ul class="grid grid-cols-[repeat(auto-fill,minmax(148px,1fr))] gap-3">
    {#each list as service (service.key)}<ServiceCard {service} standing={standing(service)} look="tile" onopen={open} />{/each}
  </ul>
{/snippet}

{#snippet lines(title: string, list: Service[])}
  <section class="flex flex-col gap-3 [content-visibility:auto]" style:contain-intrinsic-size={heightOf(list.length)}>
    {@render head(title)}
    <ul class="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3">
      {#each list as service (service.key)}<ServiceCard {service} standing={standing(service)} look="row" onopen={open} />{/each}
    </ul>
  </section>
{/snippet}

{#snippet ready(cards: ReadyCardData[])}
  <ul class="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3.5">
    {#each cards as card (card.id)}
      <ReadyCard {card} owned={shelf.owned(card)} onput={put && (() => put(card))} />
    {/each}
  </ul>
{/snippet}

{#snippet abilities(list: SkillCard[])}
  <ul class="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3">
    {#each list as skill (skill.id)}
      <li class="min-w-0">
        <a class="flex min-h-17 items-center gap-3 rounded-[20px] border border-line bg-card px-3" href={skillHref(skill.id)}>
          <IconTile icon={SKILL_ICONS[skill.icon]} tone={skill.color} size={42} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-semibold">{skill.name}</span>
            <span class="truncate text-13 text-muted">{skill.about}</span>
          </span>
          <Icon name="chevronDown" class="-rotate-90 text-muted" />
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet subjects()}
  <div class="flex-none overflow-x-auto">
    <div class="w-max">
      <Segmented label={r.subjectsLabel} options={(['all', ...READY_SUBJECTS] as const).map((value) => ({ value, label: r.subjects[value] }))} bind:value={subject} />
    </div>
  </div>
{/snippet}

<SectionPage
  app={view === 'services' ? undefined : 'prontos'}
  title={view === 'services' ? s.kinds.services : undefined}
  note={view === 'services' ? s.servicesNote : undefined}
  back={view === 'services' ? READY : narrow.current ? APPS : undefined}
  aside={narrow.current ? undefined : search}
  roomy
>
  <div class="flex flex-col gap-3.5" bind:clientWidth={wide}>
    {#if narrow.current}{@render search()}{/if}
    {#if view !== 'services'}
      <div class="flex-none overflow-x-auto">
        <div class="w-max">
          <Segmented label={s.kindsLabel} options={KINDS.map((value) => ({ value, label: s.kinds[value] }))} bind:value={() => view ?? 'all', go} />
        </div>
      </div>
    {/if}
    {#if failure}<Alert>{failure}</Alert>{/if}
    <p class="sr-only" role="status">{found ? s.results(found.count) : ''}</p>

    {#if found}
      {#if found.services.length > 0}
        {@render lines(s.kinds.services, found.services)}
      {/if}
      {#each [{ title: r.bots, list: found.cards.filter((card) => card.bot) }, { title: r.tasks, list: found.cards.filter((card) => !card.bot) }] as section (section.title)}
        {#if section.list.length > 0}
          <section class="flex flex-col gap-3">
            {@render head(section.title)}
            {@render ready(section.list)}
          </section>
        {/if}
      {/each}
      {#if found.abilities.length > 0}
        <section class="flex flex-col gap-3">
          {@render head(s.kinds.skills)}
          {@render abilities(found.abilities)}
        </section>
      {/if}
      {#if found.stored.length > 0}
        <StoreSkills list={found.stored} kept={skills} whole />
      {/if}
      {#if found.count === 0}<p class="text-muted">{r.none}</p>{/if}
    {:else if view === 'services'}
      <Segmented label={s.chips} apart options={chips} bind:value={chip} />
      {#each groups as group (group.title)}
        {#if group.list.length > 0}
          {@render lines(group.title, group.list)}
        {/if}
      {/each}
      {#if chip === 'linked' && linked.length === 0 && own.length === 0}<p class="text-muted">{s.nothingLinked}</p>{/if}
      {#if (chip === 'all' || chip === 'linked') && own.length > 0}<OwnServices connectors={own} />{/if}
      {#if app.owns && app.advanced}
        <div class="flex flex-wrap items-center gap-3.5 rounded-[22px] bg-field px-4 py-3.5">
          <Icon name="plus" size={28} class="text-muted" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="font-semibold">{s.notFound}</span>
            <span class="text-13 text-muted">{s.addAny}</span>
          </span>
          <Button class="h-11 bg-card px-4.5" onclick={() => (adding = {})}>{t.connectors.add}</Button>
        </div>
      {/if}
    {:else if view === 'bots' || view === 'routines'}
      {@render subjects()}
      {const list = $derived(readyOf(view === 'bots'))}
      {#if list.length > 0}
        {@render ready(list)}
      {:else}
        <p class="text-muted">{r.none}</p>
      {/if}
    {:else if view === 'skills'}
      {@render head(s.here)}
      {#if here.length > 0}
        {@render abilities(here)}
      {:else}
        <p class="text-muted">{s.noSkills}</p>
      {/if}
      <StoreSkills list={ours} kept={skills} />
    {:else}
      <div class="grid gap-3.5 min-[1100px]:grid-cols-[minmax(0,1fr)_330px]">
        {#if highlight}
          <Highlight card={highlight} owned={shelf.owned(highlight)} onsee={put && (() => put(highlight))} />
        {:else}
          <div class="min-h-49 rounded-[26px] bg-field max-mid:min-h-42"></div>
        {/if}
        <section class="flex flex-col gap-1 rounded-[26px] border border-line bg-card p-4">
          {@render head(s.linked, first.length > 0 ? storeHref('services') : undefined)}
          <ul class="flex flex-col">
            {#each first as item ('service' in item ? item.service.key : item.connector.id)}
              <li>
                <button type="button" class="flex min-h-11.5 w-full items-center gap-2.5 text-left" onclick={() => ('service' in item ? open(item.service) : showLinked())}>
                  {#if 'service' in item}
                    <ServiceMark service={item.service} size={32} />
                  {:else}
                    <BrandMark src={item.connector.icon ? `/connectors/${item.connector.id}/icon` : markAt(item.connector.address)} other={{ icon: 'plug', tone: 'green' }} size={32} />
                  {/if}
                  <span class="min-w-0 flex-1 truncate font-medium">{item.name}</span>
                  {#if item.on}
                    <span class="flex items-center gap-[5px] text-13 font-medium text-green-ink"><Icon name="check" size={16} />{s.isLinked}</span>
                  {:else if 'service' in item}
                    <span class="flex h-9 items-center rounded-full border border-outline px-3.5 font-medium">{s.enter}</span>
                  {:else}
                    <span class="text-13 text-muted">{s.off}</span>
                  {/if}
                </button>
              </li>
            {:else}
              <li class="text-13 text-muted">{s.nothingLinked}</li>
            {/each}
          </ul>
        </section>
      </div>
      {#if brazil.length > 0}
        <section class="flex flex-col gap-3">
          {@render head(s.brazil, storeHref('services'))}
          {@render tiles(brazil)}
        </section>
      {/if}
      <section class="flex flex-col gap-3">
        {@render head(s.kinds.services, storeHref('services'))}
        {@render tiles(front)}
      </section>
      {#if frontBots.length > 0}
        <section class="flex flex-col gap-3">
          {@render head(s.kinds.bots, storeHref('bots'))}
          <ul class="grid grid-cols-[repeat(auto-fit,minmax(280px,1fr))] gap-3">
            {#each frontBots as card (card.id)}
              {#if card.bot}
                <li class="flex min-h-23 items-center gap-3.5 rounded-[22px] border border-line bg-card px-4 py-3">
                  <Bot agent={card.ready} size={52} state="resting" still />
                  <span class="flex min-w-0 flex-1 flex-col">
                    <h3 class="truncate text-15 font-semibold">{card.title}</h3>
                    <span class="truncate text-13 text-muted" title={card.detail}>{card.detail}</span>
                    <span class="truncate text-12 text-muted" title={may(card, r.may)}>{may(card, r.may)}</span>
                  </span>
                  {#if shelf.owned(card)}
                    <Tag tone="green">{r.owned}</Tag>
                  {:else if put}
                    <Button class="h-11 px-4" aria-label={r.putNamed(card.title)} onclick={() => put(card)}>{r.put}</Button>
                  {/if}
                </li>
              {/if}
            {/each}
          </ul>
        </section>
      {/if}
    {/if}
  </div>
</SectionPage>

{#if opened}
  <Opened card={opened} {shelf} {workspace} onclose={() => (opened = undefined)} />
{/if}

{#if openedService}
  {#key openedKey}
    <ServiceDialog
      service={openedService}
      connector={links.get(openedService.key)}
      {workspace}
      onopen={open}
      ontalk={openedService.key === 'slack'
        ? () => {
            openedKey = undefined
            talking = 'slack'
          }
        : undefined}
      onown={app.owns && app.advanced
        ? ({ name, address }) => {
            openedKey = undefined
            adding = { suggested: { name, address } }
          }
        : undefined}
      onkey={app.owns
        ? ({ key }) => {
            openedKey = undefined
            adding = { pick: key }
          }
        : undefined}
      onclose={() => (openedKey = undefined)}
    />
  {/key}
{/if}

{#if talking}
  {const service = $derived(services.find((one) => one.key === talking))}
  {const bot = $derived(app.settings && botOf(app.settings.notices, talking))}
  <ChatBotDialog way={talking} onclose={() => (talking = undefined)}>
    {#snippet head()}
      {#if service}<ServiceHead {service} status={bot && !bot.error ? [s.isLinked, 'text-green-ink'] : [s.official(service.name), 'text-muted']} />{/if}
    {/snippet}
  </ChatBotDialog>
{/if}

{#if adding}
  <ConnectorDialog {...adding} onclose={() => (adding = undefined)} />
{/if}
