<script lang="ts">
  import type { AgentColor } from '../lib/protocol'
  import Icon from './Icon.svelte'
  import type { IconSource } from './icons'

  type Props = { app: { icon: IconSource; color: AgentColor | 'red' }; size?: number }
  let { app, size = 52 }: Props = $props()
</script>

<!-- The name is always written next to it. -->
<Icon name={app.icon} color={app.color} {size} />
