<script lang="ts">
  import Icon from './Icon.svelte'
  import { more } from './moreIcons'

  let { text }: { text: string } = $props()
</script>

<!-- What the program holds to, whatever is chosen. -->
<p class="flex items-start gap-2 text-13 text-muted">
  <Icon name={more.lock} size={16} />
  <span class="min-w-0 flex-1">{text}</span>
</p>
