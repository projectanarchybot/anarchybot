<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { MailAccount } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** What goes with a link just made: it is sent from here when there is where to send it from. */
  type Props = { address: string; link: string }
  let { address, link }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** Whether what was typed about the person is where to write to them. */
  const written = $derived(/^\S+@\S+$/.test(address))

  let account = $state.raw<MailAccount>()
  let sent = $state(false)

  $effect(() => {
    void link
    sent = false
    // Without it, the link is still there to be copied.
    if (written) app.ask({ type: 'mailAccounts' }).then((accounts) => (account = accounts[0]), () => {})
  })

  function send(from: string) {
    void asking.run(async () => {
      const draft = await app.ask({
        type: 'putMailDraft',
        draft: { account: from, to: [address], subject: t.people.mailSubject, text: t.people.mailText(app.myName, link) },
      })
      await app.ask({ type: 'sendMailDraft', id: draft.id, changedAt: draft.changedAt })
      sent = true
    })
  }
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#if sent}
  <p class="text-13 text-muted">{t.people.sentTo(address)}</p>
{:else if written && account}
  {const from = $derived(account.id)}
  <Button class="h-10 self-start px-4" aria-busy={asking.busy} onclick={() => send(from)}>{t.people.sendByMail}</Button>
{:else}
  <p class="text-13 text-muted">{t.people.send}</p>
{/if}
