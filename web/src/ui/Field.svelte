<script module lang="ts">
  export type FieldAttributes = { id: string; 'aria-invalid': boolean; 'aria-describedby': string | undefined }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  import { more } from './moreIcons'

  type Props = {
    label: string
    /** What was refused, said under the control. */
    error?: string
    /** Read before typing: under the label, over the control. */
    help?: string
    /** The help is under the control instead. */
    helpBelow?: boolean
    /** The refusal has a sign before it. */
    marked?: boolean
    /** Takes the attributes that tie the control to its label and error. */
    children: Snippet<[FieldAttributes]>
  }
  let { label, error, help, helpBelow = false, marked = false, children }: Props = $props()

  const id = $props.id()
  const errorId = `${id}-error`
  const helpId = `${id}-help`
  const describedBy = $derived([help !== undefined && helpId, error !== undefined && errorId].filter(Boolean).join(' ') || undefined)
</script>

{#snippet told()}
  {#if help !== undefined}<p class="text-13 text-muted" id={helpId}>{help}</p>{/if}
{/snippet}

<div class="flex flex-col gap-2">
  <div class="flex flex-col">
    <!-- Named, for a control that has words of its own to be read with it. -->
    <label class="font-medium" for={id} id="{id}-label">{label}</label>
    {#if !helpBelow}{@render told()}{/if}
  </div>
  {@render children({ id, 'aria-invalid': error !== undefined, 'aria-describedby': describedBy })}
  {#if helpBelow}{@render told()}{/if}
  {#if error !== undefined}
    <p class={['text-13 text-red-ink', marked && 'flex items-start gap-2']} id={errorId} role="alert">
      {#if marked}<Icon name={more.triangleAlert} size={16} />{/if}<span class="min-w-0">{error}</span>
    </p>
  {/if}
</div>
