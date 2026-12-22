<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { CallAddress, Routine, Routines, Workspace } from '../lib/protocol'
  import { NEW_ROUTINE_ID, routineHref } from '../lib/route'
  import { t } from '../lib/texts'
  import Tabs from '../Tabs.svelte'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Icon from '../ui/Icon.svelte'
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

{#if !narrow.current || !open}
  <div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full max-mid:w-full">
    <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
      <header class="flex flex-none items-center gap-3 px-7 py-6 max-mid:px-3 max-mid:py-2">
        {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href="#/" />{/if}
        <div class="min-w-0 flex-1">
          <h1 class="text-28 font-semibold max-mid:text-22">{t.routines.title}</h1>
          {#if !narrow.current}<p class="text-muted">{t.routines.subtitle}</p>{/if}
        </div>
        {#if narrow.current}
          <IconButton icon="plus" label={t.routines.add} look="strong" size={44} href={routineHref(NEW_ROUTINE_ID)} />
        {:else}
          <a
            class="flex h-10 flex-none items-center gap-2 rounded-full bg-strong px-4.5 font-medium text-on-strong"
            href={routineHref(NEW_ROUTINE_ID)}
          >
            <Icon name="plus" size={16} />{t.routines.add}
          </a>
        {/if}
      </header>
      <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 max-mid:pb-2">
        {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
        {#if routines}<RoutineList routines={routines.list} selected={id} onturn={turn} />{/if}
      </div>
    </main>
    {#if narrow.current}<Tabs />{/if}
  </div>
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
