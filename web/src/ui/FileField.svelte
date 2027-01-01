<script lang="ts">
  import { t } from '../lib/page-texts'
  import Field from './Field.svelte'
  import FilePick from './FilePick.svelte'

  /** A field for one file: a button of ours, and beside it the name of what was chosen. */
  type Props = { label: string; accept: string; file?: File; error?: string; onpicked: (file: File) => void }
  let { label, accept, file, error, onpicked }: Props = $props()

  const nameId = $props.id()
  let chooser: HTMLElement | undefined

  export const focus = () => chooser?.focus()
</script>

<Field {label} {error}>
  {#snippet children(field)}
    <div class="flex items-center gap-3">
      <!-- Named by what it says and then by the field, and described by the file chosen. -->
      <FilePick
        id={field.id}
        class="h-11 px-4.5"
        label={file ? t.flows.changeFile : t.flows.chooseFile}
        {accept}
        aria-labelledby="{field.id} {field.id}-label"
        aria-describedby={[file && nameId, field['aria-describedby']].filter(Boolean).join(' ') || undefined}
        {onpicked}
        {@attach (button: HTMLElement) => void (chooser = button)}
      />
      {#if file}<span class="min-w-0 truncate text-muted" id={nameId}>{file.name}</span>{/if}
    </div>
  {/snippet}
</Field>
