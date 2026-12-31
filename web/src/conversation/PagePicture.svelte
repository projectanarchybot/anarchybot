<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'

  /** How the page ended where the bot used the browser. Only whose browser it was is told. */
  let { conversationId, messageId }: { conversationId: string; messageId: string } = $props()

  const app = useApp()
  const picture = latest(() => {
    const question = { type: 'pagePicture', conversationId, messageId } as const
    return () => app.ask(question)
  })

  // As a file of the page: the policy of the page draws no picture written into an address.
  let address = $state<string>()
  $effect(() => {
    if (!picture.value) return
    const bytes = Uint8Array.from(atob(picture.value), (byte) => byte.charCodeAt(0))
    const made = URL.createObjectURL(new Blob([bytes], { type: 'image/jpeg' }))
    address = made
    return () => URL.revokeObjectURL(made)
  })
</script>

{#if address}
  <img class="h-35 w-60 max-w-full rounded-2xl border border-line object-cover object-top" src={address} alt={t.lastPage} />
{/if}
