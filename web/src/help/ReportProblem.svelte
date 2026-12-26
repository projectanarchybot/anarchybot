<script lang="ts">
  import { download } from '../lib/download'
  import { t } from '../lib/page-texts'
  import { problems } from '../lib/problems'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { device, reportText } from './report'

  /** Nothing is sent by anyone: the person reads the file and takes it where they want. */
  type Props = { onback: () => void; onclose: () => void }
  let { onback, onclose }: Props = $props()

  let said = $state('')
  let joined = $state(true)
  let seeing = $state(false)

  const written = $derived(
    reportText(t.helpDesk.file, said, joined ? { version: __VERSION__, device: device(navigator.userAgent), errors: problems() } : undefined),
  )
  const save = () => download(t.helpDesk.file.name, new Blob([written], { type: 'text/plain;charset=utf-8' }))
</script>

<Dialog title={t.helpDesk.tell} onback={seeing ? () => (seeing = false) : onback} {onclose} onsubmit={save}>
  {#if seeing}
    <p class="mb-2 text-13 text-muted">{t.helpDesk.goes}</p>
    <pre class="rounded-2xl bg-field p-3.5 font-sans text-13 [overflow-wrap:anywhere] whitespace-pre-wrap">{written}</pre>
  {:else}
    <div class="flex flex-col gap-4">
      <Field label={t.helpDesk.what}>
        {#snippet children(field)}
          <textarea class="control min-h-20 py-3 max-mid:text-16" maxlength="2000" {...field} bind:value={said}></textarea>
        {/snippet}
      </Field>
      <SwitchLine name={t.helpDesk.join} help={t.helpDesk.joinNote} get={() => joined} set={(on) => (joined = on)} />
    </div>
  {/if}
  {#snippet actions()}
    {#if !seeing}<Button look="quiet" class="h-10 px-4.5 max-mid:h-13" onclick={() => (seeing = true)}>{t.helpDesk.see}</Button>{/if}
    <Button look="strong" class="h-10 px-4.5 max-mid:h-13 max-mid:flex-1 max-mid:text-16" type="submit">{t.helpDesk.download}</Button>
  {/snippet}
</Dialog>
