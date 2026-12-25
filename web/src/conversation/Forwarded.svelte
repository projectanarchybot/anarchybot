<script lang="ts">
  import type { MessageView } from '../lib/conversation.svelte'
  import { MarkdownStream } from '../lib/markdown'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import Tag from '../ui/Tag.svelte'

  /** An answer sent on to a group: whose it is, where from, and what it said, as the bot wrote it. */
  let { message }: { message: MessageView } = $props()

  const blocks = $derived.by(() => {
    const markdown = new MarkdownStream()
    markdown.push(message.plainText)
    markdown.close()
    return [...markdown.settled, ...markdown.tail]
  })
</script>

<div class="flex flex-col items-start gap-2 text-ink">
  <Tag><Icon name="send" size={14} />{t.sendOn.from(message.origin!.bot, message.origin!.title)}</Tag>
  <Markdown {blocks} />
</div>
