<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'
  import IconButton from './IconButton.svelte'
  import { more } from './moreIcons'

  /** `label` says what the button copies. */
  type Props = { text: string; label?: string; size?: number; /** In words instead of the drawing. */ spelled?: boolean }
  let { text, label = t.copy, size, spelled = false }: Props = $props()

  let copied = $state(false)
  // Only secure pages may write to the clipboard.
  const canCopy = 'clipboard' in navigator

  async function copy() {
    await navigator.clipboard.writeText(text)
    copied = true
  }
</script>

{#if canCopy && spelled}
  <Button look="quiet" class="h-11 px-3" onclick={() => void copy()}>{copied ? t.copied : label}</Button>
{:else if canCopy}
  <IconButton icon={copied ? 'check' : more.copy} {label} {size} onclick={() => void copy()} />
{/if}
<span class="sr-only" role="status">{copied ? t.copied : ''}</span>
