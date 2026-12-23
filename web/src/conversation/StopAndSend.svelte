<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  let { onstop }: { onstop: () => void } = $props()
</script>

<Button class="flex h-11 items-center gap-2 self-center px-4" onclick={onstop}>
  <Icon name={more.refresh} size={16} />
  {t.conversing.stop}
</Button>
