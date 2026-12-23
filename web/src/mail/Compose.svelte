<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { MailAccount } from '../lib/protocol'
  import Input from '../linking/Input.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import { CHASE_DAYS } from './groups'

  type Props = { accounts: MailAccount[]; account?: string; onclose: () => void }
  let { accounts, account, onclose }: Props = $props()

  const app = useApp()
  const sending = new Asking()

  let from = $state(untrack(() => account ?? accounts[0]!.id))
  let to = $state('')
  let subject = $state('')
  let text = $state('')
  /** Kept once made, so that a second try does not leave a copy behind. */
  let made: string | undefined

  async function send() {
    if (to.trim() === '' || text.trim() === '') return
    const sent = await sending.run(async () => {
      const people = to.split(/[,;]/).map((one) => one.trim()).filter(Boolean)
      const draft = await app.ask({ type: 'putMailDraft', draft: { id: made, account: from, to: people, subject, text } })
      made = draft.id
      await app.ask({ type: 'sendMailDraft', id: draft.id, changedAt: draft.changedAt, chaseDays: CHASE_DAYS })
    })
    if (sent) onclose()
  }
</script>

<Dialog title={t.mailPage.sendTitle} submitLabel={t.mailPage.send} busy={sending.busy} {onclose} onsubmit={() => void send()}>
  <div class="flex flex-col gap-4">
    {#if accounts.length > 1}
      <Field label={t.mailPage.account}>
        {#snippet children(field)}
          <Select {...field} value={from} onchoose={(chosen) => (from = chosen)}>
            {#each accounts as one (one.id)}<option value={one.id}>{one.name}</option>{/each}
          </Select>
        {/snippet}
      </Field>
    {/if}
    <Input label={t.mailPage.toField} bind:value={to} inputmode="email" required />
    <Input label={t.mailPage.subject} bind:value={subject} />
    <Field label={t.mailPage.text}>
      {#snippet children(field)}
        <textarea class="control min-h-40 py-3 text-16" required {...field} bind:value={text}></textarea>
      {/snippet}
    </Field>
    {#if sending.failure}<Alert>{sending.failure}</Alert>{/if}
  </div>
</Dialog>
