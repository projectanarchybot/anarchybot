<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { CallAddress, Routine, Routines, Workspace } from '../lib/protocol'
  import { APPS, NEW_ROUTINE_ID, routineHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import AddLink from '../ui/AddLink.svelte'
  import Alert from '../ui/Alert.svelte'
  import { planOf } from './plan'
  import RoutineForm from './RoutineForm.svelte'
  import RoutineList from './RoutineList.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const changing = new Asking()

  let routines = $state.raw<Routines>()
  /** Told once by the server: here so that the form of a new routine can give way to its own. */
  let told = $state.raw<{ id: string; address: CallAddress }>()

  const id = $derived(app.route.page === 'routines' ? app.route.id : undefined)
  const selected = $derived(routines?.list.find((one) => one.id === id))
  const open = $derived(id !== undefined && (id === NEW_ROUTINE_ID || selected !== undefined))

  // Shown only until the person goes elsewhere.
  $effect(() => {
    const current = id
    untrack(() => {
      if (told?.id !== current) told = undefined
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
    void changing.run(async () => (routines = await app.ask({ type: 'putRoutine', routine: { ...planOf(routine), on } })))
  }
</script>

{#snippet add()}
  <!-- Whoever only reads adds nothing. -->
  {#if app.participates}<AddLink label={t.routinesPage.add} href={routineHref(NEW_ROUTINE_ID)} />{/if}
{/snippet}

{#if !narrow.current || !open}
  <SectionPage app="rotinas" back={narrow.current ? APPS : undefined} aside={add}>
    <!-- The rows have room of their own around them. -->
    <div class="mid:-mx-3">
      {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
      {#if routines}<RoutineList routines={routines.list} selected={id} onturn={turn} />{/if}
    </div>
  </SectionPage>
{/if}
{#if routines && open}
  {#key id}
    <RoutineForm
      {workspace}
      routine={selected}
      public={routines.public}
      address={told?.id === id ? told?.address : undefined}
      onaddress={(of, address) => (told = { id: of, address })}
      onchange={(latest) => (routines = latest)}
    />
  {/key}
{/if}
