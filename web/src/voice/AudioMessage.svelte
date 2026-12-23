<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Attachment } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import { player } from './player.svelte'
  import { HEARD_RATE, WAV_HEADER } from './sound'
  import Wave, { bars } from './Wave.svelte'

  /** A recording of the person, above what was understood of it. */
  let { recording }: { recording: Attachment } = $props()

  const app = useApp()
  const playing = $derived(player.key === recording.id && !player.paused)
  const length = $derived(((recording.bytes - WAV_HEADER) / (HEARD_RATE * 2)) * 1000)

  $effect(() => {
    const id = recording.id
    return () => {
      if (player.key === id) player.stop()
    }
  })
</script>

<div class="flex min-w-60 items-center gap-3 pb-2">
  <span class="flex rounded-full bg-strong text-on-strong max-mid:bg-on-strong max-mid:text-strong">
    <IconButton
      icon={playing ? more.pause : 'play'}
      label={playing ? t.voice.pause : t.voice.play}
      size={44}
      onclick={() => player.toggle(recording.id, HEARD_RATE, (signal) => app.sound({ attachmentId: recording.id }, signal))}
    />
  </span>
  <Wave levels={bars(18)} height={26} />
  <span class="flex-none text-13 tabular-nums">{stopwatch(player.key === recording.id ? player.elapsed : length)}</span>
</div>
{#if player.failed === recording.id}<p class="pb-2 text-13" role="alert">{t.voice.unspeakable}</p>{/if}
