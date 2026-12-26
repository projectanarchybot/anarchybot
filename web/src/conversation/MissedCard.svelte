<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { since } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Missed, MissedLine } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'

  /** What was said in the group while the person was away, summed up only when asked for. */
  type Props = { conversation: ConversationView; missed: Missed }
  let { conversation, missed }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const KINDS = ['decided', 'waits', 'changed'] as const
  let lines = $state.raw<MissedLine[]>()

  const sumUp = () =>
    asking.run(async () => (lines = await app.ask({ type: 'sumUpMissed', conversationId: conversation.id })))
</script>

<section class="flex flex-col gap-3 rounded-[18px] bg-field px-3.5 py-2" aria-label={t.inGroup.missed(missed.count, since(missed.since, roughNow()))}>
  <div class="flex min-h-11 items-center gap-3">
    <IconTile icon={more.messages} tone="violet" />
    <p class="min-w-0 flex-1">
      <span class="block leading-5 font-semibold">{t.inGroup.missed(missed.count, since(missed.since, roughNow()))}</span>
      <span class="block truncate text-13 text-muted">{conversation.title}</span>
    </p>
    {#if lines}
      <IconButton icon="x" label={t.inGroup.closeSummary} size={36} onclick={() => (conversation.missed = undefined)} />
    {:else}
      <Button class="h-9 px-3.5 max-mid:h-11" aria-busy={asking.busy} onclick={() => void sumUp()}>{asking.busy ? t.inGroup.summing : t.inGroup.sumUp}</Button>
    {/if}
  </div>
  {#if lines}
    <div class="flex max-h-60 flex-col gap-3 overflow-y-auto pb-2">
      {#each KINDS as kind (kind)}
        {const these = $derived(lines.filter((line) => line.kind === kind))}
        {#if these.length > 0}
          <div>
            <h3 class="text-13 font-semibold text-violet-ink">{t.inGroup.missedKinds[kind]}</h3>
            {#each these as line (line.messageId + line.text)}
              <button type="button" class="block min-h-9 w-full text-left text-15 leading-[23px] max-mid:min-h-11" onclick={() => (app.sought = { conversationId: conversation.id, messageId: line.messageId })}>
                {line.text}
              </button>
            {/each}
          </div>
        {/if}
      {/each}
      {#if lines.length === 0}<p class="text-13 text-muted">{t.inGroup.nothingMissed}</p>{/if}
    </div>
  {/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</section>
