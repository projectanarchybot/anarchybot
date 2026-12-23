<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Agent, Item } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import NameField from '../ui/NameField.svelte'
  import BotSelect from './BotSelect.svelte'

  /** `item` is the task being changed; without one it is a new one, with `title` to begin with. */
  type Props = { bots: Agent[]; item?: Item; title?: string; onclose: () => void }
  let { bots, item, title = '', onclose }: Props = $props()

  const app = useApp()
  const saving = new Asking()

  // What the dialog opened with, not what arrives while it is filled in.
  const start = untrack(() => item)
  let name = $state(start?.title ?? untrack(() => title))
  let notes = $state(start?.text ?? '')
  let bot = $state(start?.agentId ?? '')
  let day = $state(start?.day ?? '')

  async function save() {
    const agent = bots.find((one) => one.id === bot)?.name ?? (start?.agentId ? 'none' : undefined)
    const changedDay = day !== (start?.day ?? '')
    const written = { title: name.trim(), text: notes.trim(), ...(agent && { agent }), ...(changedDay && { date: day }) }
    const task = start
      ? { ...written, id: start.id, version: start.version }
      : { ...written, id: newId(), version: 0, kind: 'task' }
    if (await saving.run(() => app.ask({ type: 'saveItem', item: task }))) onclose()
  }
</script>

<Dialog title={start ? t.board.change : t.board.add} submitLabel={t.form.save} busy={saving.busy} {onclose} onsubmit={() => name.trim() !== '' && void save()}>
  <div class="flex flex-col gap-4">
    {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
    <NameField bind:value={name} maxlength={200} />
    <Field label={t.board.notes}>
      {#snippet children(field)}
        <textarea class="control min-h-20 py-3 max-mid:text-16" {...field} bind:value={notes}></textarea>
      {/snippet}
    </Field>
    <BotSelect {bots} bind:value={bot} none={t.board.later} />
    <Field label={t.board.when}>
      {#snippet children(field)}
        <input type="date" class="control h-12 max-mid:text-16" {...field} bind:value={day} />
      {/snippet}
    </Field>
  </div>
</Dialog>
