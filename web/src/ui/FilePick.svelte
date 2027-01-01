<script lang="ts">
  import type { Attachment } from 'svelte/attachments'
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Button from './Button.svelte'

  /** How it is placed and named goes to the button, which is what is seen, reached and read. */
  type Props = Pick<HTMLButtonAttributes, 'id' | 'class' | 'aria-labelledby' | 'aria-describedby'> & {
    label: string
    accept: string
    multiple?: boolean
    onpicked: (file: File) => void
    [attached: symbol]: Attachment<HTMLButtonElement>
  }
  let { label, accept, multiple = false, onpicked, ...rest }: Props = $props()

  let input = $state<HTMLInputElement>()

  function picked() {
    const chosen = Array.from(input!.files ?? [])
    // The same file may be chosen again.
    input!.value = ''
    chosen.forEach(onpicked)
  }
</script>

<!-- Files chosen by a button of ours, told one at a time: the control of the browser speaks its own language. -->
<Button onclick={() => input?.click()} {...rest}>{label}</Button>
<input class="hidden" type="file" {accept} {multiple} aria-label={label} bind:this={input} onchange={picked} />
