<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  /** Said here rather than sending the person to an address of someone else. */
  let open = $state(false)
</script>

<Button look="quiet" class="flex h-11 items-center gap-2 self-start px-0" aria-expanded={open} onclick={() => (open = !open)}>
  <Icon name={more.externalLink} size={16} />{t.linking.how}
</Button>
{#if open}<p class="text-13 text-muted" role="status">{t.linking.howText}</p>{/if}
