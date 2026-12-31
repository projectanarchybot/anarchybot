<script lang="ts">
  import type { Picked } from '../lib/protocol'
  import Icon from '../ui/Icon.svelte'
  import Tag from '../ui/Tag.svelte'
  import { useIcon, useName } from './uses'

  /** What a sent message asked the bot to use. */
  let { uses }: { uses: Picked[] } = $props()
</script>

<div class="flex flex-wrap justify-end gap-1.5">
  {#each uses as use (use.kind + use.id)}
    <Tag><Icon name={useIcon(use)} size={14} />{useName(use)}</Tag>
  {/each}
</div>
