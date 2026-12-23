<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import { listenTo } from './listen'
  import { player } from './player.svelte'
  import Wave, { bars } from './Wave.svelte'

  /**
   * Listening to what a bot wrote. `spoken`: the question was spoken, so the button is in sight;
   * otherwise it is behind the menu of the message.
   */
  type Props = { messageId: string; spoken: boolean }
  let { messageId, spoken }: Props = $props()

  const app = useApp()
  const current = $derived(player.key === messageId)

  const toggle = () => listenTo(app, messageId)

  $effect(() => {
    const id = messageId
    // The sound stops with the button.
    return () => {
      if (player.key === id) player.stop()
    }
  })
</script>

{#if current}
  <div class="flex h-11 items-center gap-3 self-start rounded-full border border-line bg-card pr-4 pl-1.5">
    <!-- Drawn at 32, pressed at 44. -->
    <span class="relative flex size-8 flex-none rounded-full bg-strong text-on-strong">
      <span class="absolute -inset-1.5 flex">
        <IconButton icon={player.paused ? 'play' : more.pause} label={player.paused ? t.voice.resume : t.voice.pause} size={44} iconSize={15} onclick={toggle} />
      </span>
    </span>
    <Wave levels={bars(14)} height={20} class="w-24 flex-none text-violet" />
    <span class="text-13 text-muted tabular-nums">{stopwatch(player.elapsed)}</span>
  </div>
{:else if spoken}
  <Button class="flex h-11 items-center gap-2 self-start px-4" onclick={toggle}><Icon name={more.volume} size={16} />{t.voice.listen}</Button>
{/if}
{#if player.failed === messageId}<p class="text-13 text-red-ink" role="alert">{t.voice.unspeakable}</p>{/if}
