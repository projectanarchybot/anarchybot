<script lang="ts">
  import Icon from '../ui/Icon.svelte'

  let { text }: { text: string } = $props()
</script>

<p class="flex items-start gap-2 text-13 leading-[18px] text-muted">
  <Icon name="shield" size={16} color="green" />
  <span class="min-w-0 flex-1">{text}</span>
</p>
