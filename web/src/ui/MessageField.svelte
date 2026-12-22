<script lang="ts">
  import type { HTMLTextareaAttributes, KeyboardEventHandler } from 'svelte/elements'
  import { touch } from '../lib/app.svelte'

  type Props = Omit<HTMLTextareaAttributes, 'value'> & { value: string; element?: HTMLTextAreaElement; onsend: () => void }
  let { value = $bindable(), element = $bindable(), onsend, onkeydown, class: extra, ...rest }: Props = $props()

  /** Enter sends and Shift+Enter breaks the line. On a touch keyboard Enter only breaks the line: there is a button. */
  const press: KeyboardEventHandler<HTMLTextAreaElement> = (event) => {
    onkeydown?.(event)
    if (event.defaultPrevented || event.key !== 'Enter' || event.shiftKey || event.isComposing || touch.current) return
    event.preventDefault()
    onsend()
  }
</script>

<textarea
  class={['field-sizing-content resize-none outline-none placeholder:text-muted', extra]}
  bind:value
  bind:this={element}
  onkeydown={press}
  {...rest}
></textarea>
