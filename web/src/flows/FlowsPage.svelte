<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { Flow, Routine, Workspace } from '../lib/protocol'
  import { flowHref, APPS, NEW_FLOW_ID, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import AddLink from '../ui/AddLink.svelte'
  import FlowForm from './FlowForm.svelte'
  import FlowList from './FlowList.svelte'
  import RunDialog from './RunDialog.svelte'
  import { accepted, newFlow } from './flow'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  let flows = $state.raw<Flow[]>()
  let routines = $state.raw<Routine[]>([])
  /** The flow being asked what to run for. */
  let starting = $state<string>()

  const id = $derived(app.route.page === 'flows' ? app.route.id : undefined)
  const selected = $derived(flows?.find((one) => one.id === id))
  const open = $derived(id !== undefined && (id === NEW_FLOW_ID || selected !== undefined))

  // Anything that happens may have changed them: another tab, another project, a routine.
  $effect(() => {
    void workspace
    app.ask({ type: 'flows' }).then(
      (latest) => (flows = accepted(latest)),
      () => {},
    )
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest.list),
      () => {},
    )
  })
</script>

{#snippet add()}
  <!-- Whoever only reads adds nothing. -->
  {#if app.participates}<AddLink label={t.flows.add} href={flowHref(NEW_FLOW_ID)} />{/if}
{/snippet}

{#if !narrow.current || !open}
  <SectionPage app="fluxos" back={narrow.current ? APPS : undefined} aside={add}>
    <!-- The rows have room of their own around them. -->
    <div class="mid:-mx-3">
      {#if flows}<FlowList {workspace} {flows} {routines} selected={id} />{/if}
    </div>
  </SectionPage>
{/if}
{#if flows && open}
  {#key id}
    <FlowForm {workspace} flow={selected} initial={selected ?? newFlow(workspace, newId())} onchange={(latest) => (flows = accepted(latest))} onrun={(flowId) => (starting = flowId)} />
  {/key}
{/if}
{#if starting}
  <RunDialog flowId={starting} onclose={() => (starting = undefined)} />
{/if}
