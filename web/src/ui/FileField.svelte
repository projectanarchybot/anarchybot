<script lang="ts">
  import { t } from '../lib/page-texts'
  import Field from './Field.svelte'
  import FilePick from './FilePick.svelte'

  /** A field for files: a button of ours, and beside it the name of the one chosen. Who takes several lists them under the field. */
  type Props = { label: string; accept: string; multiple?: boolean; file?: File; error?: string; onpicked: (file: File) => void }
  let { label, accept, multiple, file, error, onpicked }: Props = $props()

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
        {multiple}
        aria-labelledby="{field.id} {field.id}-label"
        aria-describedby={[file && nameId, field['aria-describedby']].filter(Boolean).join(' ') || undefined}
        {onpicked}
        {@attach (button: HTMLElement) => void (chooser = button)}
      />
      {#if file}<span class="min-w-0 truncate text-muted" id={nameId}>{file.name}</span>{/if}
    </div>
  {/snippet}
</Field>
