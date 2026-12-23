<script lang="ts">
  import type { AgentColor } from '../lib/protocol'
  import Icon from './Icon.svelte'
  import type { IconSource } from './icons'

  type Props = { app: { icon: IconSource; color?: AgentColor | 'red' }; size?: number }
  let { app, size = 52 }: Props = $props()
</script>

<!-- The name is always written next to it. -->
<span
  class="flex flex-none items-center justify-center text-white shadow-[inset_0_1px_0_#ffffff40]"
  style:width="{size}px"
  style:height="{size}px"
  style:border-radius="{Math.round(size * 0.3)}px"
  style:background="var(--{app.color ?? 'strong'})"
>
  <Icon name={app.icon} size={Math.round(size * 0.5)} />
</span>
