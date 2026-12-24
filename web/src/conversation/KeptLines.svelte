<script lang="ts">
  import { canCopy, copy } from '../lib/clipboard'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import MenuItem from '../ui/MenuItem.svelte'
  import { more } from '../ui/moreIcons'
  import { linkTo } from './linkItems'

  type Props = {
    conversation: ConversationView
    /** Closes the menu and then does this. */
    choose: (then: () => void) => void
    /** What to say to who cannot see that the menu did it. */
    oncopied: (said: string) => void
  }
  let { conversation, choose, oncopied }: Props = $props()
</script>

{#if canCopy}
  <MenuItem name={t.kept.copyLink} icon={more.link} onclick={() => choose(() => void copy(linkTo(conversation.id)).then((done) => done && oncopied(t.kept.linkCopied)))} />
{/if}
<MenuItem name={t.kept.download} icon={more.download} href="/transcripts/{encodeURIComponent(conversation.id)}" download onclick={() => choose(() => {})} />
