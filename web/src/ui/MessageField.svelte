<script lang="ts">
  import type { HTMLTextareaAttributes } from 'svelte/elements'

  type Props = Omit<HTMLTextareaAttributes, 'value'> & { value: string; element?: HTMLTextAreaElement; onsend: () => void }
  let { value = $bindable(), element = $bindable(), onsend, class: extra, ...rest }: Props = $props()

  /** Enter sends and Shift+Enter breaks the line. On a touch keyboard Enter only breaks the line: there is a button. */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing || matchMedia('(pointer: coarse)').matches) return
    event.preventDefault()
    onsend()
  }
</script>

<textarea
  class={['field-sizing-content resize-none outline-none placeholder:text-muted', extra]}
  bind:value
  bind:this={element}
  {onkeydown}
  {...rest}
></textarea>
