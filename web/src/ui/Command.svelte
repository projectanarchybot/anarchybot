<script lang="ts">
  import CopyButton from './CopyButton.svelte'

  /** `label` says what the button copies. */
  type Props = { command: string; label?: string }
  let { command, label }: Props = $props()
</script>

<div class="flex items-center gap-1 rounded-xl bg-field pr-1">
  <code class="command min-w-0 flex-1">{command}</code>
  <CopyButton text={command} {label} />
</div>
