<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { AppChat, ChatBot, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { askingAgain, chatNames, takeFocus } from './chats'

  /** Ties a chat of Slack or of Discord: the person writes to the bot and taps the number it sent. */
  type Props = {
    way: AppChat
    bot: ChatBot
    change: (question: SettingsQuestion) => Promise<boolean>
  }
  let { way, bot, change }: Props = $props()

  const app = useApp()
  const name = $derived(chatNames[way])
  const failed = $derived(bot.wait?.failed)
  const numbers = $derived(bot.wait?.numbers ?? [])
  /** The wait is over, and another only begins when asked. */
  const over = $derived(failed === 'expired' || failed === 'crowded')
  /** Why there are no numbers to tap any more: the focus was on one of them. */
  const ended = $derived(numbers.length === 0 ? failed : undefined)
  let picking = $state(false)
  let reason = $state<HTMLElement>()
  let waiting = $state<HTMLElement>()

  const begin = () => change({ type: 'awaitChat', way })

  // The server waits while this window is open, and is asked again where it forgot.
  $effect(() => {
    if (!bot.wait) untrack(() => void begin())
  })
  $effect(() => askingAgain(app))
  onDestroy(() => void app.change({ type: 'endChatWait', way }).catch(() => {}))

  // Where the wait is over, the button that begins another takes it instead.
  $effect(() => {
    if (ended === 'missed' || ended === 'often') reason?.focus()
  })

  async function retry() {
    await begin()
    await tick()
    waiting?.focus()
  }

  async function pick(number: number) {
    if (picking) return
    picking = true
    await change({ type: 'pickChatNumber', way, number })
    picking = false
  }
</script>

{#if failed}
  <div class="rounded-[14px]" tabindex="-1" bind:this={reason}><Alert>{t.notices.tieFailed[failed]}</Alert></div>
{/if}
{#if over}
  <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => void retry()} {@attach takeFocus}>{t.pill.retry}</Button>
{:else if failed !== 'often'}
  {#if bot.open}
    <a class="finger flex h-11 items-center self-center rounded-full surface px-4.5 font-medium" href={bot.open} target="_blank" rel="noreferrer">{t.notices.openApp(name)}</a>
  {/if}
  <div class="flex flex-col gap-3 rounded-[14px]" role="status" tabindex="-1" bind:this={waiting}>
    {#if numbers.length > 0}
      <p>{t.notices.tapNumber}</p>
      <div class="flex gap-2">
        {#each numbers as number (number)}
          <Button class="h-12 flex-1 text-16" inert={picking} onclick={() => void pick(number)}>{number}</Button>
        {/each}
      </div>
    {:else}
      <p class="flex items-center gap-2.5"><Spinner size={16} />{bot.open ? t.notices.writeThere(bot.name) : t.notices.findBot(bot.name, name)}</p>
    {/if}
  </div>
{/if}
