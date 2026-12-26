<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import { pushSupport, subscribePush } from '../lib/push'
  import { remembered } from '../lib/storage'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /**
   * The offer of notices, under the first task seen ending in this browser: never on arrival, and once.
   * What is kept is the answer it was made under, or `answered`.
   */
  type Props = { messageId: string }
  let { messageId }: Props = $props()

  const KEY = 'noticeOffer'
  const app = useApp()
  const asking = new Asking()
  let shown = $state(false)

  function close() {
    remembered.write(KEY, 'answered')
    shown = false
  }

  async function accept() {
    await asking.run(async () => {
      const subscription = await subscribePush(app.settings!.notices.pushKey)
      if (subscription) await app.change({ type: 'subscribe', ...subscription, language: window.language })
      close()
    })
  }

  onMount(async () => {
    if ((remembered.read(KEY) ?? messageId) !== messageId) return
    if (pushSupport() !== 'ready' || Notification.permission !== 'default') return
    // Claimed before anything is waited for, so that two answers that end together make one offer.
    remembered.write(KEY, messageId)
    // Fetched before the button is pressed, so that asking the browser still counts as a press.
    await asking.run(() => app.change({ type: 'settings' }))
    if (!app.settings || app.settings.notices.subscribed) return
    shown = true
  })
</script>

{#if shown}
  <section class="flex max-w-105 flex-col gap-3.5 rounded-[22px] border border-line bg-card p-4" aria-label={t.notices.offerYes}>
    <p>{t.notices.offer}</p>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <div class="flex items-center justify-between gap-2">
      <Button look="quiet" class="h-11 px-3" onclick={close}>{t.notices.offerNo}</Button>
      <Button look="strong" class="h-11 px-5" onclick={() => void accept()}>{t.notices.offerYes}</Button>
    </div>
  </section>
{/if}
