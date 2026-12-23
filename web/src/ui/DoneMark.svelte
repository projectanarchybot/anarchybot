<script lang="ts">
  import Icon from './Icon.svelte'

  type Props = { size?: number; tone?: 'green' | 'blue' }
  let { size = 24, tone = 'green' }: Props = $props()
</script>

<span class={['flex flex-none items-center justify-center rounded-full text-white', tone === 'blue' ? 'bg-blue' : 'bg-green']} style:width="{size}px" style:height="{size}px">
  <Icon name="check" size={Math.round(size * 0.62)} />
</span>
