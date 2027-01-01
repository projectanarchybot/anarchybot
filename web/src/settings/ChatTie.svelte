<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { NoticeWay, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'

  /** How often the server is asked whether the code was typed in the chat. */
  const ASK_AGAIN_MS = 2000

  type Props = {
    way: Exclude<NoticeWay, 'push'>
    tied: boolean
    code?: string
    /** A link that opens the chat with what ties it already written: nobody copies the code. */
    open?: { href: string; label: string }
    /** Said once the chat is tied, and before the code where there is no such link. */
    chatting: string
    sending?: string
    change: (question: SettingsQuestion) => void
  }
  let { way, tied, code, open, chatting, sending, change }: Props = $props()

  const app = useApp()

  const NEW_CODE: Record<Props['way'], SettingsQuestion> = {
    telegram: { type: 'newTelegramCode' },
    whatsapp: { type: 'newWhatsappCode' },
    slack: { type: 'newChatCode', way: 'slack' },
    discord: { type: 'newChatCode', way: 'discord' },
  }
  const newCode = () => change(NEW_CODE[way])

  $effect(() => {
    if (tied) return
    const timer = setInterval(() => void app.change({ type: 'settings' }).catch(() => {}), ASK_AGAIN_MS)
    return () => clearInterval(timer)
  })

  // Whoever did not connect it has no code yet.
  onMount(() => {
    if (!app.owns && !tied && !code) newCode()
  })
</script>

{#if tied}
  <p>{chatting}</p>
  <!-- The owner disconnects everything instead. -->
  {#if !app.owns}
    <RemoveButton label={t.notices.untie} title={t.notices.untieTitle} text={t.notices.untieText} onremove={() => change({ type: 'untieChat', way })} />
  {/if}
{:else}
  {#if open && code}
    <a class="finger flex h-11 items-center self-center rounded-full surface px-4.5 font-medium" href={open.href} target="_blank" rel="noreferrer">{open.label}</a>
  {/if}
  <div role="status">
    {#if code && open}
      <p>{t.notices.readyThere}</p>
    {:else if code}
      <p>{sending}</p>
      <p class="text-28 font-semibold tracking-widest">{code}</p>
    {:else}
      <p>{t.notices.codeGone}</p>
    {/if}
  </div>
  <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={newCode}>{t.notices.newCode}</Button>
{/if}
