<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import Icon from './Icon.svelte'
  import IconButton from './IconButton.svelte'

  /** `tall` in the header of an app whose own buttons are as tall as a finger needs. */
  type Props = { label: string; href: string; tall?: boolean }
  let { label, href, tall = false }: Props = $props()
</script>

<!-- What makes a new one, at the end of the header of its app. On a phone there is room only for the sign. -->
{#if narrow.current}
  <IconButton icon="plus" {label} look="strong" size={44} {href} />
{:else}
  <a class={['flex flex-none items-center gap-2 rounded-full bg-strong px-4.5 font-medium text-on-strong', tall ? 'h-11' : 'h-10']} {href}>
    <Icon name="plus" size={16} />{label}
  </a>
{/if}
