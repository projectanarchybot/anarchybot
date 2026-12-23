<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { conversationHref, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { conversation: ConversationView; offer: string; onleave: () => void }
  let { conversation, offer, onleave }: Props = $props()

  const app = useApp()
  let chosen = $state(false)

  /** A refusal is already logged by the connection: the offer stays, to be chosen again. */
  async function choose(separate: boolean) {
    chosen = true
    const about = { conversationId: conversation.id, messageId: offer }
    const to = newId()
    try {
      await app.ask(separate ? { type: 'separate', ...about, newConversationId: to } : { type: 'keepHere', ...about })
    } catch {
      chosen = false
      return
    }
    if (separate) location.hash = conversationHref(to)
    else onleave()
  }
</script>

<section class="flex flex-col gap-3.5" aria-label={t.long.other}>
  <div class="flex min-h-15 items-center gap-3 rounded-[18px] bg-field px-3.5 py-2">
    <span class="flex size-9 flex-none items-center justify-center rounded-xl bg-violet-soft text-violet-ink">
      <Icon name={more.split} size={17} />
    </span>
    <p class="min-w-0 flex-1">
      <span class="block font-semibold">{t.long.other}</span>
      <span class="block text-13 text-muted">{t.long.otherNote}</span>
    </p>
    <Button class="h-11 px-4" onclick={() => choose(true)} inert={chosen}>{t.long.separate}</Button>
  </div>
  <Button look="quiet" class="h-11 self-end px-3" onclick={() => choose(false)} inert={chosen}>{t.long.stay}</Button>
</section>
