<script lang="ts">
  import { choosable } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { plain } from '../lib/mention'
  import { t } from '../lib/page-texts'
  import type { ReadyBot, Workspace } from '../lib/protocol'
  import { APPS } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Receive from '../sharing/Receive.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import { botCards, SUBJECTS, taskCards, type ReadyCardData, type Subject } from './catalogue'
  import { may } from './may'
  import PutDialog from './PutDialog.svelte'
  import ReadyCard from './ReadyCard.svelte'
  import { r } from './words'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const tasks = taskCards()
  let bots = $state.raw<ReadyBot[]>([])
  /** The names of what the person already has, of each kind. */
  let routines = $state.raw<string[]>([])
  let automations = $state.raw<string[]>([])
  let flows = $state.raw<string[]>([])
  let subject = $state<'all' | Subject>('all')
  let query = $state('')
  let opened = $state.raw<ReadyCardData>()

  app.ask({ type: 'readyBots' }).then(
    (latest) => (bots = latest),
    () => {},
  )

  $effect(() => {
    void workspace.routinesRev
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest.list.map((one) => one.name)),
      () => {},
    )
  })

  $effect(() => {
    void workspace.automationsRev
    app.ask({ type: 'automations' }).then(
      (latest) => (automations = latest.list.map((one) => one.name)),
      () => {},
    )
  })

  $effect(() => {
    void workspace
    app.ask({ type: 'flows' }).then(
      (latest) => (flows = latest.map((one) => one.name)),
      () => {},
    )
  })

  const jobs = $derived(new Set(choosable(workspace.agents).map((one) => plain(one.role))))

  function owned(card: ReadyCardData): boolean {
    if (card.bot) return card.jobs.some((job) => jobs.has(plain(job)))
    return { routine: routines, automation: automations, flow: flows }[card.kind].includes(card.title)
  }

  const shown = $derived.by(() => {
    const wanted = plain(query.trim())
    return [...botCards(bots), ...tasks].filter((card) => (subject === 'all' || card.subject === subject) && plain(`${card.title} ${card.detail}`).includes(wanted))
  })
  const sections = $derived(
    [
      { title: r.bots, list: shown.filter((card) => card.bot) },
      { title: r.tasks, list: shown.filter((card) => !card.bot) },
    ].filter((section) => section.list.length > 0),
  )

  /** A thing that reads an app not linked yet is put all the same, and says so. */
  const needs = ({ reach }: ReadyCardData): string[] =>
    [reach.calendar && !app.linked.calendar && t.apps.agenda, reach.mail && !app.linked.mail && t.apps.email].flatMap((name) => (name ? [r.needs(name)] : []))
</script>

{#snippet search()}
  <SearchField class="w-70 max-mid:w-full" label={r.search} bind:value={query} />
{/snippet}

<SectionPage app="prontos" note={r.note} back={narrow.current ? APPS : undefined} aside={narrow.current ? undefined : search} roomy>
  <div class="flex flex-col gap-3.5">
    {#if narrow.current}{@render search()}{/if}
    <div class="flex-none overflow-x-auto">
      <div class="w-max">
        <Segmented label={r.subjectsLabel} options={(['all', ...SUBJECTS] as const).map((value) => ({ value, label: r.subjects[value] }))} bind:value={subject} />
      </div>
    </div>
    {#each sections as section (section.title)}
      <section class="flex flex-col gap-3.5">
        <h2 class="flex min-h-8 items-center text-16 font-semibold">{section.title}</h2>
        <ul class="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3.5">
          {#each section.list as card (card.id)}
            <ReadyCard {card} owned={owned(card)} onput={app.participates ? () => (opened = card) : undefined} />
          {/each}
        </ul>
      </section>
    {:else}
      <p class="text-muted">{r.none}</p>
    {/each}
  </div>
</SectionPage>

{#if opened?.bot}
  <Receive
    picked={[{ path: 'bot.json', text: opened.file }]}
    ready={opened.ready.key}
    note={[r.canDo(opened.name, may(opened, r.may)), ...needs(opened)].join(' ')}
    onclose={() => (opened = undefined)}
  />
{:else if opened}
  <PutDialog card={opened} {workspace} needs={needs(opened)} onclose={() => (opened = undefined)} />
{/if}
