<script lang="ts">
  import type { Quote } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  /** What a message of the person is about, over its bubble. */
  let { quotes }: { quotes: Quote[] } = $props()
</script>

{#each quotes as quote (quote.messageId + quote.piece)}
  <p class="flex max-w-[500px] items-center gap-1.5 text-13 text-muted max-mid:max-w-[84%]">
    <Icon name={more.cornerUpLeft} size={14} />
    <span class="sr-only">{t.conversing.about}</span>
    <span class="min-w-0 truncate">{quote.piece}</span>
  </p>
{/each}
