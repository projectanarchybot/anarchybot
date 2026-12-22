<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Routine } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import RoutineList from '../routines/RoutineList.svelte'
  import { planOf } from '../routines/plan'
  import Alert from '../ui/Alert.svelte'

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
    void changing.run(async () => ({ list: routines } = await app.ask({ type: 'putRoutine', routine: { ...planOf(routine), on } })))
  }
</script>

<section class="card gap-2.5!">
  <h3 class="text-15 font-semibold">{t.form.unasked}</h3>
  {#if changing.failure}<Alert>{changing.failure}</Alert>{/if}
  <RoutineList routines={routines.filter((one) => one.agentId === agentId)} onturn={turn} />
</section>
