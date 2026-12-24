<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { type Voice, VOICES } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Select from '../ui/Select.svelte'
  import { hearVoice, voiceKey } from '../voice/listen'
  import { player } from '../voice/player.svelte'

  /** The voice the bot speaks with, from a closed list, and how each one sounds. */
  let { voice, onchoose }: { voice: Voice; onchoose: (voice: Voice) => void } = $props()

  const app = useApp()
  const playing = $derived(player.key === voiceKey(voice) && !player.paused)
  const named = (one: Voice) => one.split('_').map((word) => word[0]!.toUpperCase() + word.slice(1)).join(' ')
</script>

<div class="flex items-center gap-2">
  <Select class="flex-1" aria-label={t.form.voice} value={voice} onchoose={(one) => onchoose(one as Voice)}>
    {#each VOICES as one (one)}
      <option value={one}>{named(one)}</option>
    {/each}
  </Select>
  <IconButton
    icon={playing ? more.pause : 'play'}
    label={playing ? t.voice.pause : t.form.hearVoice}
    look="outline"
    size={44}
    onclick={() => hearVoice(app, voice)}
  />
</div>
{#if player.failed === voiceKey(voice)}
  <p class="text-13 text-red-ink" role="alert">{t.voice.unspeakable}</p>
{/if}
<p class="text-13 text-muted">{t.form.voiceCredits}</p>
