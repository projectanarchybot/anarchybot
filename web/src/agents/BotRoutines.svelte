<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Routine } from '../lib/protocol'
  import { NEW_ROUTINE_ID, routineHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import RoutineList from '../routines/RoutineList.svelte'
  import { planOf } from '../routines/plan'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'

  /** What a bot does without being asked. */
  type Props = { agentId: string }
  let { agentId }: Props = $props()

  const app = useApp()
  const changing = new Asking()
  let routines = $state.raw<Routine[]>([])

  $effect(() => {
    void app.workspace
    app.ask({ type: 'routines' }).then(
      ({ list }) => (routines = list),
      () => {},
    )
  })

  function turn(routine: Routine, on: boolean) {
    void changing.inTurn([routine.id, on], async () => ({ list: routines } = await app.ask({ type: 'putRoutine', routine: { ...planOf(routine), on } })))
  }
</script>

<section class="card gap-2.5! rounded-3xl!">
  <header class="flex items-center">
    <h3 class="flex-1 text-16 font-semibold">{t.form.unasked}</h3>
    {#if app.participates}
      <a class="finger flex h-10 items-center gap-2 rounded-full surface px-4 font-medium" href={routineHref(NEW_ROUTINE_ID)}>
        <Icon name="plus" size={16} />{t.form.newUnasked}
      </a>
    {/if}
  </header>
  {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
  <RoutineList routines={routines.filter((one) => one.agentId === agentId)} onturn={turn} byApp />
</section>
