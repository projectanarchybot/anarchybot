<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'
  import CopyButton from './CopyButton.svelte'

  /** `value` is what is read, `text` what is copied, and `label` says what that is. */
  type Props = HTMLInputAttributes & { value: string; text: string; label: string }
  let { value, text, label, ...field }: Props = $props()
</script>

<!-- A line to read and copy, never to type in. -->
<div class="flex h-12 items-center gap-2 rounded-[14px] border border-outline bg-field pr-1 pl-4">
  <input class="min-w-0 flex-1 truncate bg-transparent" readonly {value} {...field} />
  <CopyButton {text} {label} />
</div>
