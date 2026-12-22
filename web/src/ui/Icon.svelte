<script lang="ts">
  import { icons, type IconName } from './icons'

  type Props = { name: IconName; size?: number; class?: string }
  let { name, size = 18, class: extra }: Props = $props()
</script>

<!-- Only the files listed in icons.ts, bundled with the app: nothing from outside gets here. -->
<span class={['icon', extra]} style:--size="{size}px" aria-hidden="true">{@html icons[name]}</span>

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
