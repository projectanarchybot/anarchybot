<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { daysBetween, timeOfDay } from '../lib/format'
  import { capitalized, shortDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { ConversationQuestion, Scheduled } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import LaterDialog from './LaterDialog.svelte'
  import { tell } from './tell'

  /** What the person keeps to be sent later here, each to be changed or taken out until it goes. */
  let { conversation }: { conversation: ConversationView } = $props()

  const app = useApp()
  let changing = $state.raw<Scheduled>()

  function said(at: number): string {
    const days = daysBetween(at, roughNow())
    const day = days === 0 ? t.today : days === -1 ? t.tomorrow : shortDay(at)
    return `${capitalized(day)}, ${timeOfDay(at)}`
  }

  const ask = (question: ConversationQuestion) => void tell(app, conversation, question)
</script>

<ul class="flex max-h-44 flex-col gap-2.5 overflow-y-auto">
  {#each conversation.scheduled as one (one.id)}
    <li class="flex flex-none items-center gap-3 rounded-[18px] bg-card py-1 pr-1 pl-3 ring-1 ring-line ring-inset">
      <IconTile icon="clock" tone="blue" />
      <button type="button" class="flex min-h-11 min-w-0 flex-1 flex-col justify-center text-left" aria-label={t.later.change(`${said(one.at)}, ${one.text}`)} onclick={() => (changing = one)}>
        <span class="leading-5 font-semibold">{said(one.at)}</span>
        {#if one.failed}<span class="text-13 leading-[18px] text-red-ink">{t.later.failed}</span>{/if}
        <span class="truncate text-13 leading-[18px] text-muted">{one.text}</span>
      </button>
      <IconButton icon="x" label={t.later.cancel(one.text)} size={44} iconSize={16} onclick={() => ask({ type: 'unschedule', conversationId: conversation.id, messageId: one.id })} />
    </li>
  {/each}
</ul>

{#if changing}
  <LaterDialog
    title={t.later.changing}
    text={changing.text}
    at={changing.at}
    onclose={() => (changing = undefined)}
    onsave={(text, at) => {
      ask({ type: 'reschedule', conversationId: conversation.id, messageId: changing!.id, text, at })
      changing = undefined
    }}
  />
{/if}
