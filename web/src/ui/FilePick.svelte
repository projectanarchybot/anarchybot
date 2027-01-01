<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Button from './Button.svelte'

  /** Everything else goes to the button, which is what is seen, reached and read. */
  type Props = Omit<HTMLButtonAttributes, 'onclick'> & { label: string; accept: string; onpicked: (file: File) => void }
  let { label, accept, onpicked, ...rest }: Props = $props()

  let input = $state<HTMLInputElement>()

  function picked() {
    const file = input!.files?.[0]
    // The same file may be chosen again.
    input!.value = ''
    if (file) onpicked(file)
  }
</script>

<!-- One file, chosen by a button of ours: the control of the browser speaks its own language. -->
<Button onclick={() => input?.click()} {...rest}>{label}</Button>
<input class="hidden" type="file" {accept} aria-label={label} bind:this={input} onchange={picked} />
