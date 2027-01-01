<!-- The recording of a call, in the conversation it was in. -->
<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { downloadFrom } from '../lib/download'
  import { writtenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Attachment } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import { player } from '../voice/player.svelte'
  import { HEARD_RATE, WAV_HEADER } from '../voice/sound'

  type Props = { conversation: ConversationView; file: Attachment }
  let { conversation, file }: Props = $props()

  const app = useApp()
  const playing = $derived(player.key === file.id && !player.paused)
  const minutes = $derived(Math.max(1, Math.round((file.bytes - WAV_HEADER) / (HEARD_RATE * 2 * 60))))
  const title = $derived(t.call.title(app.agent(file.recorded!.agentId).name))
  let reading = $state(false)

  // Removing goes to the bin, so nothing is asked first.
  const items = $derived([
    ...(file.heard ? [{ name: reading ? t.call.hideSaid : t.call.seeSaid, chosen: () => (reading = !reading) }] : []),
    { name: t.shelf.download, chosen: () => downloadFrom(file.name, `/files/${file.id}`) },
    ...(app.participates ? [{ name: t.remove, danger: true, chosen: () => app.removeAttachment(conversation, file.id) }] : []),
  ])

  $effect(() => {
    const id = file.id
    return () => {
      if (player.key === id) player.stop()
    }
  })
</script>

<section class="flex w-full flex-col gap-3 rounded-[22px] surface p-4" aria-label={title}>
  <div class="flex items-center gap-3">
    <span class="flex rounded-full bg-strong text-on-strong">
      <IconButton
        icon={playing ? more.pause : 'play'}
        label={playing ? t.voice.pause : t.voice.play}
        size={44}
        onclick={() => player.toggle(file.id, HEARD_RATE, (signal) => app.sound({ attachmentId: file.id }, signal))}
      />
    </span>
    <div class="min-w-0 flex-1">
      <h3 class="truncate text-16 font-semibold">{title}</h3>
      <p class="text-13 text-muted">{writtenAt(file.recorded!.at, roughNow(), false)}, {t.call.minutes(minutes)}</p>
    </div>
    <RowMenu label={t.call.recordingOptions} size={44} {items} />
  </div>
  {#if player.failed === file.id}<p class="text-13" role="alert">{t.voice.unspeakable}</p>{/if}
  {#if reading}<p class="text-15 leading-[22px] whitespace-pre-line [overflow-wrap:anywhere]">{file.heard}</p>{/if}
</section>
