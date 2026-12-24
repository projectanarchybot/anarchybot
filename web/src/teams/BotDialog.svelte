<script lang="ts">
  import { nameProblem, type NameProblem } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import TextField from '../sites/TextField.svelte'
  import type { Row } from './rows'

  type Props = {
    row: Row
    /** The other rows, whose names it cannot take. */
    others: Row[]
    workspace: Workspace
    onkeep: (row: Row) => void
    onremove?: () => void
    onclose: () => void
  }
  let { row, others, workspace, onkeep, onremove, onclose }: Props = $props()

  // svelte-ignore state_referenced_locally
  let name = $state(row.name)
  // svelte-ignore state_referenced_locally
  let role = $state(row.role)
  // svelte-ignore state_referenced_locally
  let does = $state(row.does)
  let problem = $state<NameProblem>()

  function keep() {
    const called = name.trim()
    problem = nameProblem(called, [...workspace.agents, ...others], row.id)
    if (called === '' || problem) return
    const said = does.trim()
    // What was written by the person is what it is told.
    onkeep({ ...row, name: called, role: role.trim(), does: said, instructions: said === row.does ? row.instructions : undefined })
  }
</script>

<Dialog title={row.name === '' ? t.teams.addBot : `${t.teams.change} ${row.name}`} submitLabel={t.teams.done} {onclose} onsubmit={keep} width={440}>
  {#snippet aside()}
    {#if onremove}<Button look="quiet" class="h-10 px-2 text-red-ink" onclick={onremove}>{t.teams.remove}</Button>{/if}
  {/snippet}
  <div class="flex flex-col gap-3.5">
    <Field label={t.teams.botName} error={problem && t.form.nameProblem[problem]}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" required data-autofocus {...field} bind:value={name} />
      {/snippet}
    </Field>
    <TextField label={t.teams.botArea} bind:value={role} />
    <TextField label={t.teams.botDoes} bind:value={does} />
  </div>
</Dialog>
