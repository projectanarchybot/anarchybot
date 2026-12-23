<script lang="ts">
  import type { AgentColor } from '../lib/protocol'
  import { icons, type IconSource } from './icons'

  type Props = {
    name: IconSource
    size?: number
    /** Absent, it is drawn in the colour of the text, and the piece shows what is behind it. */
    color?: AgentColor | 'red'
    class?: string
  }
  let { name, size = 18, color, class: extra }: Props = $props()
</script>

<!-- Only drawings bundled with the app: nothing from outside gets here. -->
<span class={['icon', color && 'lit', extra]} style:--size="{size}px" style:color={color && `var(--${color})`} aria-hidden="true">
  {@html typeof name === 'string' ? icons[name] : name.svg}
</span>

<style>
  .icon {
    display: inline-flex;
    flex: none;
    width: var(--size);
    height: var(--size);
  }

  .icon :global(svg) {
    width: 100%;
    height: 100%;
  }

  .icon :global(.body) {
    fill-rule: evenodd;
  }

  .icon :global(.piece) {
    display: none;
  }

  .lit :global(.body) {
    fill-rule: nonzero;
  }

  .lit :global(.piece) {
    display: inline;
    fill: #0b0c0e;
  }

  .lit :global(.mark) {
    fill: #fff;
  }
</style>
