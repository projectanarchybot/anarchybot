<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { MailMessage } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { writtenAt } from '../lib/page-format'
  import { roughNow } from '../lib/clock.svelte'

  type Props = {
    subject: string
    /** Absent while it is on its way, and for what answers no message. */
    message?: MailMessage
    menu: { name: string; chosen: () => void }[]
    /** Where the way back leads, on a phone. */
    back: string
    onclose: () => void
    /** The reply ready, or the way to write one. */
    reply: Snippet
  }
  let { subject, message, menu, back, onclose, reply }: Props = $props()
</script>

{#snippet options()}
  {#if menu.length > 0}<RowMenu label={t.mailPage.more} size={44} items={menu} />{/if}
{/snippet}

<!-- Only the words of the message, as they are: nothing linked is loaded, and no address is opened by itself. -->
{#snippet words()}
  {#if message}
    <p class="text-13 text-muted">{message.from.name || message.from.address}, {writtenAt(message.at, roughNow(), true)}</p>
    <p class="text-15 leading-6 break-words whitespace-pre-wrap max-mid:text-16">{message.text}</p>
    {#if message.cut}<p class="text-13 text-muted">{t.mailPage.cut}</p>{/if}
    {#if message.attachments.length > 0}<p class="text-13 text-muted">{t.mailPage.files(message.attachments.join(', '))}</p>{/if}
  {/if}
{/snippet}

{#if narrow.current}
  <main class="flex min-h-0 min-w-0 flex-1 flex-col">
    <header class="flex h-15 flex-none items-center gap-1 px-3">
      <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={back} />
      <h1 class="min-w-0 flex-1 truncate text-16 font-semibold">{subject}</h1>
      {@render options()}
    </header>
    <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-5 pt-2">{@render words()}</div>
    <div class="flex max-h-[70%] flex-none flex-col overflow-y-auto rounded-t-[28px] surface px-4 pt-4 pb-7">{@render reply()}</div>
  </main>
{:else}
  <aside class="flex min-h-0 w-80 flex-none flex-col gap-4 overflow-y-auto rounded-[24px] surface p-6 wide:w-110" aria-label={subject}>
    <div class="flex items-start gap-2">
      <h2 class="min-w-0 flex-1 text-20 font-semibold break-words">{subject}</h2>
      {@render options()}
      <IconButton icon="x" label={t.close} size={44} onclick={onclose} />
    </div>
    {@render words()}
    <span class="flex-1"></span>
    {@render reply()}
  </aside>
{/if}
