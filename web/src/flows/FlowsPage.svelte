<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { Flow, Routine, Workspace } from '../lib/protocol'
  import { flowHref, APPS, NEW_FLOW_ID, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import FlowForm from './FlowForm.svelte'
  import FlowList from './FlowList.svelte'
  import RunDialog from './RunDialog.svelte'
  import { newFlow } from './flow'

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
      (latest) => (flows = latest),
      () => {},
    )
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest.list),
      () => {},
    )
  })
</script>

{#snippet add()}
  {#if !app.participates}
    <!-- Whoever only reads adds nothing. -->
  {:else if narrow.current}
    <IconButton icon="plus" label={t.flows.add} look="strong" size={44} href={flowHref(NEW_FLOW_ID)} />
  {:else}
    <a class="flex h-10 flex-none items-center gap-2 rounded-full bg-strong px-4.5 font-medium text-on-strong" href={flowHref(NEW_FLOW_ID)}>
      <Icon name="plus" size={16} />{t.flows.add}
    </a>
  {/if}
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
    <FlowForm {workspace} flow={selected} initial={selected ?? newFlow(workspace, newId())} onchange={(latest) => (flows = latest)} onrun={(flowId) => (starting = flowId)} />
  {/key}
{/if}
{#if starting}
  <RunDialog flowId={starting} onclose={() => (starting = undefined)} />
{/if}
