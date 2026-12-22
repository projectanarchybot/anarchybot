<script module lang="ts">
  export type FieldAttributes = { id: string; 'aria-invalid': boolean; 'aria-describedby': string | undefined }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    label: string
    /** What was refused, said under the control. */
    error?: string
    /** Takes the attributes that tie the control to its label and error. */
    children: Snippet<[FieldAttributes]>
  }
  let { label, error, children }: Props = $props()

  const id = $props.id()
  const errorId = `${id}-error`
</script>

<div class="flex flex-col gap-2">
  <label class="font-medium" for={id}>{label}</label>
  {@render children({ id, 'aria-invalid': error !== undefined, 'aria-describedby': error === undefined ? undefined : errorId })}
  {#if error !== undefined}<p class="text-13 text-red-ink" id={errorId} role="alert">{error}</p>{/if}
</div>
