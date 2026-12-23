<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import { agentHref, tableHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import LinkRow from '../ui/LinkRow.svelte'
  import InsidePage from './InsidePage.svelte'
  import NewTableDialog from './NewTableDialog.svelte'

  /** The tables one bot keeps. */
  let { agentId }: { agentId: string } = $props()

  const app = useApp()
  const agent = $derived(app.agent(agentId))
  const tables = latest(() => {
    void app.workspace?.tablesRev
    const id = agentId
    return () => app.ask({ type: 'tables', agentId: id })
  })
  let making = $state(false)
</script>

<InsidePage title={t.inside.tables} sub={agent.name} back={agentHref(agentId)}>
  {#if tables.failure}<Alert>{tables.failure}</Alert>{/if}
  {#if tables.value}
    <ul class="flex flex-col gap-2">
      {#each tables.value as table (table.id)}
        <li class="rounded-3xl surface">
          <LinkRow icon="listChecks" tone={agent.color} title={table.name} note={t.tables.rows(table.rows)} href={tableHref(table.id)} />
        </li>
      {:else}
        <li class="py-6 text-center text-muted">{t.tables.empty(agent.name)}</li>
      {/each}
    </ul>
    {#if app.participates}<Button class="h-11 flex-none self-start px-4.5" onclick={() => (making = true)}>{t.tables.make}</Button>{/if}
  {/if}
</InsidePage>

{#if making}<NewTableDialog {agentId} onclose={() => (making = false)} />{/if}
