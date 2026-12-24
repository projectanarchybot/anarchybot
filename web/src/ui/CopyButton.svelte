<script lang="ts">
  import { canCopy, copy } from '../lib/clipboard'
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'
  import IconButton from './IconButton.svelte'
  import { more } from './moreIcons'

  /** `label` says what the button copies. */
  type Props = { text: string; label?: string; size?: number; /** In words instead of the drawing. */ spelled?: boolean; /** In words, as the way forward of where it is. */ strong?: boolean }
  let { text, label = t.copy, size, spelled = false, strong = false }: Props = $props()

  let copied = $state(false)
  async function copyIt() {
    copied = await copy(text)
  }
</script>

{#if canCopy && (spelled || strong)}
  <Button look={strong ? 'strong' : 'quiet'} class={strong ? 'h-10 px-4.5 max-mid:h-11' : 'h-11 px-3'} onclick={() => void copyIt()}>{copied ? t.copied : label}</Button>
{:else if canCopy}
  <IconButton icon={copied ? 'check' : more.copy} {label} {size} onclick={() => void copyIt()} />
{/if}
<span class="sr-only" role="status">{copied ? t.copied : ''}</span>
