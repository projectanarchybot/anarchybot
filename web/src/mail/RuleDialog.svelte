<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { MailFolder, MailRuleInput } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  type Props = { sender?: string; onclose: () => void }
  let { sender: from = '', onclose }: Props = $props()

  const app = useApp()
  const saving = new Asking()
  /** The value of the list that asks for the name of a folder that is not there yet. */
  const NEW = ''

  let sender = $state(untrack(() => from))
  let word = $state('')
  let folders = $state.raw<MailFolder[]>([])
  let into = $state(NEW)
  let name = $state('')
  let arrived = $state(false)

  app.ask({ type: 'mailFolders' }).then(
    (told) => {
      folders = told.folders
      into ||= told.folders[0]?.name ?? NEW
    },
    // Without the list, a folder can still be named.
    () => {},
  )

  const folder = $derived(into || name.trim())
  const rule = (): MailRuleInput => ({ sender: sender.trim(), word: word.trim(), folder, arrived })

  /** What was last typed to the end, which is when the days are asked how many it takes. */
  let typed = $state.raw({ sender: untrack(() => from), word: '' })
  const tried = latest(() => {
    const { sender, word } = typed
    // Where it goes changes nothing in what it takes.
    return sender || word ? () => app.ask({ type: 'tryMailRule', rule: { sender, word, folder: t.mailPage.newFolder } }) : undefined
  })
  const commit = () => (typed = { sender: sender.trim(), word: word.trim() })

  async function save() {
    if (!folder || !(sender.trim() || word.trim())) return
    if (await saving.run(() => app.ask({ type: 'saveMailRule', rule: rule() }))) onclose()
  }
</script>

<Dialog title={t.mailPage.newRule} submitLabel={t.form.save} busy={saving.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-4">
    {#if saving.failure || tried.failure}<Alert>{saving.failure ?? tried.failure}</Alert>{/if}
    {#snippet input(label: string, value: string, set: (value: string) => void)}
      <Field {label}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" maxlength="200" {...field} bind:value={() => value, set} onchange={commit} />
        {/snippet}
      </Field>
    {/snippet}
    {@render input(t.mailPage.ruleFrom, sender, (value) => (sender = value))}
    {@render input(t.mailPage.ruleWord, word, (value) => (word = value))}
    <Field label={t.mailPage.ruleGoes}>
      {#snippet children(field)}
        <Select class="w-full" {...field} value={into} onchoose={(chosen) => (into = chosen)}>
          {#each folders as one (one.name)}<option value={one.name}>{one.name}</option>{/each}
          <option value={NEW}>{t.mailPage.newFolder}</option>
        </Select>
      {/snippet}
    </Field>
    {#if into === NEW}
      {@render input(t.mailPage.folder, name, (value) => (name = value))}
    {/if}
    <SwitchLine
      name={t.mailPage.ruleArrived}
      help={tried.value === undefined ? undefined : t.mailPage.ruleCount(tried.value)}
      get={() => arrived}
      set={(on) => (arrived = on)}
    />
  </div>
</Dialog>
