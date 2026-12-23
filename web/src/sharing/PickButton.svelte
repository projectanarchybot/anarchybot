<script lang="ts">
  import type { BotSource, FileProblem } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import { sourcesOf } from './sources'

  type Props = {
    label: string
    /** A whole folder, as another program keeps its bots, instead of one file. */
    folder?: boolean
    onpicked: (read: BotSource[] | FileProblem) => void
  }
  let { label, folder = false, onpicked }: Props = $props()

  let input = $state<HTMLInputElement>()

  async function picked() {
    if (!input?.files?.length) return
    const read = sourcesOf(input.files)
    onpicked(await read)
    // The same files may be chosen again.
    input.value = ''
  }
</script>

<Button class="h-11 px-4" onclick={() => input?.click()}>{label}</Button>
<input class="hidden" type="file" accept={folder ? undefined : '.json,.md'} webkitdirectory={folder} aria-label={label} bind:this={input} onchange={picked} />
