<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { WhyNotice } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** Why a notice came, under the answer it brought, and the way to hear no more of it. */
  type Props = { conversationId: string; messageId: string; onclose: () => void }
  let { conversationId, messageId, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let why = $state.raw<WhyNotice>()
  let box = $state<HTMLElement>()

  async function quiet(wanted: boolean) {
    await asking.run(async () => {
      await app.ask({ type: 'quietNotice', conversationId, messageId, quiet: wanted })
      why = why && { ...why, off: wanted }
    })
  }

  /** "You may tell me" undoes what was turned off, and either way the box has said what it had to. */
  async function allow() {
    if (why?.off) await quiet(false)
    if (!asking.failure) onclose()
  }

  onMount(async () => {
    await asking.run(async () => (why = await app.ask({ type: 'whyNotice', conversationId, messageId, language: window.language })))
    await tick()
    box?.focus()
  })
</script>

{#if why || asking.failure}
  <section class="flex max-w-105 flex-col gap-2.5 rounded-[18px] bg-field p-3.5" aria-label={t.notices.why} tabindex="-1" bind:this={box}>
    {#if why}
      <p class="leading-[21px]" role="status">{why.off ? t.notices.stopped(why.subject) : why.line}</p>
      <div class="flex flex-wrap gap-1">
        {#if !why.off}
          <Button class="min-h-9 max-w-full px-3.5 py-1.5 text-13 [overflow-wrap:anywhere] pointer-coarse:min-h-11" onclick={() => void quiet(true)}>{t.notices.stopAbout(why.subject)}</Button>
        {/if}
        <Button look="quiet" class="min-h-9 px-3.5 py-1.5 text-13 pointer-coarse:min-h-11" onclick={() => void allow()}>{t.notices.mayTell}</Button>
      </div>
    {/if}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </section>
{/if}
