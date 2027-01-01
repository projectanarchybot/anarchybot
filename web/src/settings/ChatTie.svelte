<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import { askingAgain } from './chats'
  import ChatTied from './ChatTied.svelte'

  /** Ties a chat of Telegram or of WhatsApp by a link that carries the code: nobody copies it. */
  type Props = {
    way: 'telegram' | 'whatsapp'
    tied: boolean
    code?: string
    /** Opens the chat with what ties it already written. */
    open?: { href: string; label: string }
    /** Said once the chat is tied. */
    chatting: string
    change: (question: SettingsQuestion) => Promise<boolean>
  }
  let { way, tied, code, open, chatting, change }: Props = $props()

  const app = useApp()

  const newCode = () => void change({ type: way === 'telegram' ? 'newTelegramCode' : 'newWhatsappCode' })

  $effect(() => {
    if (!tied) return askingAgain(app)
  })

  // Whoever did not connect it has no code yet.
  onMount(() => {
    if (!app.owns && !tied && !code) newCode()
  })
</script>

{#if tied}
  <ChatTied {way} {chatting} {change} />
{:else}
  {#if open && code}
    <a class="finger flex h-11 items-center self-center rounded-full surface px-4.5 font-medium" href={open.href} target="_blank" rel="noreferrer">{open.label}</a>
  {/if}
  <p role="status">{code ? t.notices.readyThere : t.notices.codeGone}</p>
  <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={newCode}>{t.notices.newCode}</Button>
{/if}
