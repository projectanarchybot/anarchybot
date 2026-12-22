<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'

  type Props = {
    title: string
    name: string
    /** What saving asks, or nothing while something is still missing. */
    save: () => SettingsQuestion | undefined
    /** For what already exists: the way out of it, confirmed first. */
    removal: { label: string; title: string; text: string; question: SettingsQuestion } | undefined
    onclose: () => void
    /** What the item has besides its name. */
    children: Snippet
  }
  let { title, name = $bindable(), save, removal, onclose, children }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  async function change(question: SettingsQuestion) {
    if (await asking.run(() => app.change(question))) onclose()
  }

  function submit() {
    const question = name.trim() === '' ? undefined : save()
    if (question) void change(question)
  }
</script>

<!-- Something kept in the settings, with a name: added, changed or removed. -->
<Dialog {title} submitLabel={t.form.save} busy={asking.busy} {onclose} onsubmit={submit}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Field label={t.form.name}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" required data-autofocus {...field} bind:value={name} />
      {/snippet}
    </Field>
    {@render children()}
    {#if removal}
      <RemoveButton
        class="h-10 self-start px-4.5 max-mid:h-11"
        label={removal.label}
        title={removal.title}
        text={removal.text}
        onremove={() => void change(removal.question)}
      />
    {/if}
  </div>
</Dialog>
