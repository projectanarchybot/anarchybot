<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import NameField from '../ui/NameField.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'

  type Way = { label: string; title: string; text: string; question: SettingsQuestion }
  type Props = {
    title: string
    name: string
    /** What saving asks, or nothing while something is still missing. It may look first. */
    save: () => SettingsQuestion | undefined | Promise<SettingsQuestion | undefined>
    /** For what already exists: the way out of it, confirmed first. */
    removal: Way | undefined
    /** A way out that keeps the item. */
    leaving?: Way
    onclose: () => void
    /** What the item has besides its name. */
    children: Snippet
    /** Without it, the name is not asked. */
    named?: boolean
    /** The typing starts at the name when it comes to show after the dialog opened. */
    focusName?: boolean
    /** Said before the name. */
    lead?: Snippet
    /** `null` while there is nothing to save yet. */
    submitLabel?: string | null
    /** While saving, the button also looks it. */
    dimmed?: boolean
    onback?: () => void
    /** When the server did not take what was to be saved. */
    onrefused?: (error: unknown) => void
    /** Who asks, so that a step that is left behind takes what it was asking with it. */
    asking?: Asking
  }
  let {
    title,
    name = $bindable(),
    save,
    removal,
    leaving,
    onclose,
    children,
    named = true,
    focusName = false,
    lead,
    submitLabel,
    dimmed,
    onback,
    onrefused,
    asking = new Asking(),
  }: Props = $props()

  const app = useApp()

  async function change(question: Props['save']) {
    let changed = false
    const worked = await asking.run(async () => {
      const asked = await question()
      if (!asked) return
      await app.change(asked).catch((error: unknown) => {
        onrefused?.(error)
        throw error
      })
      changed = true
    })
    if (worked && changed) onclose()
  }

  function submit() {
    if (!named || name.trim() !== '') void change(save)
  }
</script>

<!-- Something kept in the settings, with a name: added, changed or removed. -->
<Dialog {title} submitLabel={submitLabel === null ? undefined : (submitLabel ?? t.form.save)} busy={asking.busy} {dimmed} {onback} {onclose} onsubmit={submit}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {@render lead?.()}
    {#if named}
      <div class="contents" {@attach (node) => (focusName ? node.querySelector('input')?.focus() : undefined)}>
        <NameField bind:value={name} />
      </div>
    {/if}
    {@render children()}
    {#each [leaving, removal] as way}
      {#if way}
        <RemoveButton
          class="h-10 self-start px-4.5 max-mid:h-11"
          label={way.label}
          title={way.title}
          text={way.text}
          onremove={() => void change(() => way.question)}
        />
      {/if}
    {/each}
  </div>
</Dialog>
