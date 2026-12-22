<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconName } from '../ui/icons'

  type Props = { icon: IconName; children: Snippet }
  let { icon, children }: Props = $props()
</script>

<!-- Said beside a message, about it: why this one answers it. -->
<p class="flex flex-wrap items-center gap-x-2 self-start text-13 text-muted">
  <Icon name={icon} size={16} />
  {@render children()}
</p>
