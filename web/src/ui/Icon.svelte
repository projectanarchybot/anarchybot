<script lang="ts">
  import { icons, type IconSource } from './icons'

  type Props = { name: IconSource; size?: number; class?: string }
  let { name, size = 18, class: extra }: Props = $props()
</script>

<!-- Only drawings bundled with the app: nothing from outside gets here. -->
<span class={['icon', extra]} style:--size="{size}px" aria-hidden="true">{@html typeof name === 'string' ? icons[name] : name.svg}</span>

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
</style>
