<script lang="ts">
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  /** What the message being written is about, each piece with the way to take it out. */
  let { conversation }: { conversation: ConversationView } = $props()
</script>

<ul class="flex flex-col gap-1.5">
  {#each conversation.quoting as quote, index (quote.messageId + quote.piece)}
    <li class="flex min-h-12 items-center gap-2.5 rounded-2xl bg-field pr-1 pl-3.5">
      <Icon name={more.cornerUpLeft} size={16} class="text-muted" />
      <span class="min-w-0 flex-1 truncate text-13">{quote.piece}</span>
      <IconButton
        icon="x"
        label={t.conversing.drop}
        iconSize={16}
        onclick={() => (conversation.quoting = conversation.quoting.filter((_, other) => other !== index))}
      />
    </li>
  {/each}
</ul>
