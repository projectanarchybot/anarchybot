<script lang="ts">
  import { untrack } from 'svelte'
  import ListFolders, { type Grip } from '../folders/ListFolders.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { CallAddress, FolderChange, Routine, RoutinePlan, Routines, Workspace } from '../lib/protocol'
  import { APPS, NEW_ROUTINE_ID, newId, routineHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { choosable } from '../lib/agents'
  import SectionPage from '../SectionPage.svelte'
  import AddLink from '../ui/AddLink.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Examples from '../ui/Examples.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import DayLine from './DayLine.svelte'
  import { faceOf, fromExample, ROUTINE_EXAMPLES, SHOWN_EXAMPLES } from './examples'
  import { copyOf, handed, newWatch, planOf } from './plan'
  import RoutineCalendar from './RoutineCalendar.svelte'
  import RoutineCards from './RoutineCards.svelte'
  import RoutineForm from './RoutineForm.svelte'
  import RoutineList from './RoutineList.svelte'
  import Waits from './Waits.svelte'
  import Watches from './Watches.svelte'
  import { briefWhen } from './words'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const changing = new Asking()

  let routines = $state.raw<Routines>()
  /** Told once by the server: here so that the form of a new routine can give way to its own. */
  let told = $state.raw<{ id: string; address: CallAddress }>()
  /** What the next new one begins with. */
  let example = $state.raw(handed.plan)
  delete handed.plan
  let all = $state(false)
  let view = $state<'list' | 'week' | 'month'>('list')

  const id = $derived(app.route.page === 'routines' ? app.route.id : undefined)
  const selected = $derived(routines?.list.find((one) => one.id === id))
  // What is watched has a card of its own.
  const watches = $derived(routines?.list.filter((one) => one.watch) ?? [])
  const others = $derived(routines?.list.filter((one) => !one.watch) ?? [])
  const botless = $derived(choosable(workspace.agents).length === 0)
  const open = $derived(id !== undefined && (id === NEW_ROUTINE_ID || selected !== undefined))
  const examples = $derived(
    botless
      ? []
      : ROUTINE_EXAMPLES.slice(0, all ? undefined : SHOWN_EXAMPLES).map(({ key, color, when }) => ({
          key,
          agent: faceOf(color),
          name: t.routinesPage.examples[key].name,
          detail: briefWhen(when),
        })),
  )

  // Shown only until the person goes elsewhere.
  $effect(() => {
    const current = id
    untrack(() => {
      if (told?.id !== current) told = undefined
      if (current !== NEW_ROUTINE_ID) example = undefined
    })
  })

  // Anything that happens may have changed them: a run that ended, another tab, another project.
  $effect(() => {
    void workspace
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest),
      () => {},
    )
  })

  function turn(routine: Routine, on: boolean) {
    void changing.inTurn([routine.id, on], async () => (routines = await app.ask({ type: 'putRoutine', routine: { ...planOf(routine), on } })))
  }

  function arrange(change: FolderChange) {
    void changing.inTurn(change, async () => (routines = await app.ask({ type: 'routineFolders', change })))
  }

  function begin(plan: RoutinePlan) {
    example = plan
    location.hash = routineHref(NEW_ROUTINE_ID)
  }

  const duplicate = (routine: Routine) => begin(copyOf(routine, newId(), t.routinesPage.copyName(routine.name)))

  const use = (key: string) => begin(fromExample(workspace, key as keyof typeof t.routinesPage.examples, newId()))
</script>

{#snippet add()}
  <!-- Whoever only reads adds nothing. -->
  {#if app.participates && !botless}<AddLink label={t.routinesPage.add} href={routineHref(NEW_ROUTINE_ID)} tall />{/if}
{/snippet}

{#snippet views()}
  <Segmented
    label={t.routinesPage.views.label}
    options={(['list', 'week', 'month'] as const).map((value) => ({ value, label: t.routinesPage.views[value] }))}
    bind:value={view}
  />
{/snippet}

<!-- In a folder they are lines of it; loose ones are the cards they always were. -->
{#snippet rows(ids: string[], grip: Grip, inFolder: boolean)}
  {const held = $derived(ids.flatMap((id) => others.filter((one) => one.id === id)))}
  {#if inFolder}
    <RoutineList routines={held} selected={id} {grip} onturn={turn} />
  {:else}
    <RoutineCards routines={held} selected={id} {grip} onturn={turn} />
  {/if}
{/snippet}

{#if !narrow.current || !open}
  <SectionPage app="rotinas" back={narrow.current ? APPS : undefined} aside={add} close>
    <div class="flex flex-col gap-5">
      {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
      {#if routines && view !== 'list'}
        <RoutineCalendar {workspace} {view} {views} />
      {:else if routines}
        <div class="flex">{@render views()}</div>
        {#if others.length > 0}
          <DayLine routines={others} />
          <ListFolders kind="routines" folders={routines.folders ?? []} ids={others.map((one) => one.id)} onchange={arrange} {rows} />
        {:else if botless}
          <NoBot />
        {:else}
          <p class="text-muted">{t.routinesPage.none}</p>
        {/if}
        {#if app.participates && examples.length > 0}
          <section class="flex flex-col gap-2" aria-labelledby="examples">
            <header class="flex items-center gap-2">
              <h2 class="flex-1 text-16 font-semibold" id="examples">{t.routinesPage.examplesTitle}</h2>
              <Button look="quiet" class="h-10 px-2" aria-expanded={all} onclick={() => (all = !all)}>
                {all ? t.routinesPage.seeFewer : t.routinesPage.seeAll}
              </Button>
            </header>
            <Examples label={t.routinesPage.examplesTitle} {examples} onuse={use} />
          </section>
        {/if}
        <Waits {workspace} />
        {#if !botless && (app.participates || watches.length > 0)}
          <Watches {watches} selected={id} onturn={turn} onadd={() => begin(newWatch(workspace, newId()))} />
        {/if}
      {/if}
    </div>
  </SectionPage>
{/if}
{#if routines && open}
  {#key id}
    <RoutineForm
      {workspace}
      routine={selected}
      {example}
      public={routines.public}
      address={told?.id === id ? told?.address : undefined}
      onaddress={(of, address) => (told = { id: of, address })}
      onchange={(latest) => (routines = latest)}
      onduplicate={duplicate}
      folders={routines.folders ?? []}
      onfolders={arrange}
    />
  {/key}
{/if}
