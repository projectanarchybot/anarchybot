<script lang="ts">
  import CopyButton from './CopyButton.svelte'

  /** `label` says what the button copies. `raised` where what is behind is of the colour of a field. */
  type Props = { command: string; label?: string; raised?: boolean }
  let { command, label, raised = false }: Props = $props()
</script>

<div class={['flex items-center gap-1 rounded-xl pr-1', raised ? 'bg-card' : 'bg-field']}>
  <!-- The box around it gives the colour: of its own it would cut a second shape in a raised one. -->
  <code class="command min-w-0 flex-1 bg-transparent">{command}</code>
  <CopyButton text={command} {label} />
</div>
