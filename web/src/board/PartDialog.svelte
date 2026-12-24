<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Agent, Item } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { newId } from '../lib/route'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import BotSelect from './BotSelect.svelte'
  import NamedDialog from './NamedDialog.svelte'

  /** A new part of `task`, which may wait for one of the `parts` it has. */
  type Props = { bots: Agent[]; task: Item; parts: Item[]; onclose: () => void }
  let { bots, task, parts, onclose }: Props = $props()

  const app = useApp()
  const saving = new Asking()
  let name = $state('')
  let bot = $state('')
  let waitsFor = $state('')

  async function save() {
    const agent = bots.find((one) => one.id === bot)?.name
    const item = { id: newId(), version: 0, kind: 'task', partOf: task.id, title: name.trim(), waitsFor, ...(agent && { agent }) }
    if (await saving.run(() => app.ask({ type: 'saveItem', item }))) onclose()
  }
</script>

<NamedDialog title={t.board.newPart} {saving} bind:name onsave={save} {onclose}>
  <BotSelect {bots} bind:value={bot} none={t.board.free} />
  {#if parts.length > 0}
    <Field label={t.board.afterWhich}>
      {#snippet children(field)}
        <Select class="w-full" {...field} value={waitsFor} onchoose={(chosen) => (waitsFor = chosen)}>
          <option value="">{t.board.afterNone}</option>
          {#each parts as part (part.id)}<option value={part.id}>{part.title}</option>{/each}
        </Select>
      {/snippet}
    </Field>
  {/if}
</NamedDialog>
