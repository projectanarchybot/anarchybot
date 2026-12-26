<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Approval } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Segmented from '../ui/Segmented.svelte'

  /** A no with what was missing, which the bot gets as words of the person. */
  let { approval, onback }: { approval: Approval; onback: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  let chip = $state('')
  let written = $state('')
  let sent = $state(false)

  function refuse(tell: boolean) {
    if (sent || approval.answer) return
    sent = true
    const why = tell ? [chip, written.trim()].filter(Boolean).join('. ') : ''
    void asking
      .run(() => app.ask({ type: 'answer', approvalId: approval.id, answer: 'refuse', why: why || undefined }))
      .then((done) => (sent = done))
  }
</script>

<form
  class="flex flex-col gap-3.5"
  onsubmit={(event) => {
    event.preventDefault()
    refuse(true)
  }}
>
  <h3 class="text-16 font-semibold" tabindex="-1" {@attach (heading: HTMLElement) => heading.focus()}>{t.whyNot.title}</h3>
  <Segmented label={t.whyNot.title} apart options={t.whyNot.chips.map((label) => ({ value: label, label }))} bind:value={chip} />
  <Field label={t.whyNot.field}>
    {#snippet children(field)}
      <input {...field} class="control h-11 max-mid:text-16" maxlength="400" autocomplete="off" bind:value={written} />
    {/snippet}
  </Field>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <div class="flex flex-wrap items-center justify-end gap-2">
    <Button look="quiet" class="h-11 px-3" onclick={onback}>{t.whyNot.back}</Button>
    <span class="flex-1"></span>
    <Button look="quiet" class="h-11 px-3" inert={sent} onclick={() => refuse(false)}>{t.whyNot.only}</Button>
    <Button look="strong" class="h-11 px-4.5" type="submit" inert={sent}>{t.whyNot.tell}</Button>
  </div>
</form>
