<script module lang="ts">
  import type { AgentShape } from '../lib/protocol'

  const SHAPES: Record<AgentShape, string> = {
    domes: 'M0 8.5a9 8.5 0 0 1 18 0z M0 18a9 8.5 0 0 1 18 0z',
    pinwheel:
      'M0 0h8.5v8.5A8.5 8.5 0 0 1 0 0z M18 0v8.5H9.5A8.5 8.5 0 0 0 18 0z M0 18V9.5h8.5A8.5 8.5 0 0 0 0 18z M18 18H9.5V9.5A8.5 8.5 0 0 1 18 18z',
    leaf: 'M0 0h9a9 9 0 0 1 9 9v9H9a9 9 0 0 1-9-9z',
    ring: 'M9 0a9 9 0 1 0 0 18a9 9 0 1 0 0-18z M9 5.3a3.7 3.7 0 1 1 0 7.4a3.7 3.7 0 1 1 0-7.4z',
    bowl: 'M0 8.5a9 8.5 0 0 1 18 0z M4.5 11.5h9a4.5 4.5 0 0 1-9 0z',
  }
</script>

<script lang="ts">
  import type { Agent } from '../lib/protocol'

  type Props = {
    agent: Pick<Agent, 'shape' | 'color'>
    size?: number
    /** Only the shape, to choose among others. */
    quiet?: boolean
  }
  let { agent, size = 36, quiet = false }: Props = $props()
</script>

<!-- The name is always written next to it, so the badge stays silent for screen readers. -->
<span class={['badge', quiet && 'quiet']} style:--size="{size}px" style:--color="var(--{agent.color})" aria-hidden="true">
  <svg viewBox="0 0 18 18"><path d={SHAPES[agent.shape]} fill="currentColor" fill-rule="evenodd" /></svg>
</span>

<style>
  .badge {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: var(--size);
    height: var(--size);
    border-radius: calc(var(--size) * 0.32);
    background: var(--color);
    color: #fff;
    box-shadow: inset 0 1px 0 #ffffff40;
  }

  .quiet {
    background: var(--field);
    color: var(--muted);
    box-shadow: none;
  }

  svg {
    width: 50%;
    height: 50%;
  }
</style>
