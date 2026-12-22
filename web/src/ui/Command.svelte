<script lang="ts">
  import { t } from '../lib/page-texts'
  import IconButton from './IconButton.svelte'
  import { more } from './moreIcons'

  /** `label` says what the button copies. */
  type Props = { command: string; label?: string }
  let { command, label = t.copy }: Props = $props()

  let copied = $state(false)
  // Only secure pages may write to the clipboard.
  const canCopy = 'clipboard' in navigator

  async function copy() {
    await navigator.clipboard.writeText(command)
    copied = true
  }
</script>

<div class="flex items-center gap-1 rounded-xl bg-field pr-1">
  <code class="command min-w-0 flex-1">{command}</code>
  {#if canCopy}<IconButton icon={copied ? 'check' : more.copy} {label} onclick={() => void copy()} />{/if}
  <span class="sr-only" role="status">{copied ? t.copied : ''}</span>
</div>
