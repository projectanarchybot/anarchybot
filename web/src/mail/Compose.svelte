<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { later } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import type { MailAccount, MailDraft } from '../lib/protocol'
  import Input from '../linking/Input.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import FileRow from './FileRow.svelte'
  import { CHASE_DAYS } from './groups'

  type Props = { accounts: MailAccount[]; account?: string; onclose: () => void }
  let { accounts, account, onclose }: Props = $props()

  const shelfPick = later(() => import('./ShelfPick.svelte'))
  const app = useApp()
  const sending = new Asking()

  /** A file to go: of this device or of Arquivos. `seq` once it is with the draft. */
  type Going = { key: number; name: string; bytes: number; file?: File; fileId?: string; seq?: number }

  let from = $state(untrack(() => account ?? accounts[0]!.id))
  let to = $state('')
  let cc = $state('')
  let bcc = $state('')
  let copies = $state(false)
  let subject = $state('')
  let text = $state('')
  let signed = $state(true)
  let files = $state<Going[]>([])
  let picking = $state(false)
  let chooser = $state<HTMLInputElement>()
  let keys = 0
  /** Kept once made, so that a second try does not leave a copy behind. */
  let made: string | undefined

  const signature = $derived(accounts.find((one) => one.id === from)?.signature ?? '')
  const listed = (typed: string) => typed.split(/[,;]/).map((one) => one.trim()).filter(Boolean)
  const add = (name: string, bytes: number, what: { file: File } | { fileId: string }) => files.push({ key: ++keys, name, bytes, ...what })

  async function remove(one: Going) {
    const { seq } = one
    if (seq !== undefined && !(await sending.run(() => app.ask({ type: 'removeMailDraftFile', id: made!, seq })))) return
    files = files.filter((other) => other.key !== one.key)
  }

  async function send() {
    if (to.trim() === '' || text.trim() === '') return
    const sent = await sending.run(async () => {
      const draft = { id: made, account: from, to: listed(to), cc: listed(cc), bcc: listed(bcc), subject, text, signed }
      let kept: MailDraft = await app.ask({ type: 'putMailDraft', draft })
      made = kept.id
      for (const one of files) {
        if (one.seq !== undefined) continue
        kept = one.file ? await app.attachToMail(made, one.file) : await app.ask({ type: 'attachMailFile', id: made, fileId: one.fileId! })
        one.seq = kept.files.at(-1)!.seq
      }
      await app.ask({ type: 'sendMailDraft', id: kept.id, changedAt: kept.changedAt, chaseDays: CHASE_DAYS })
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
    <Field label={t.mailPage.toField}>
      {#snippet children(field)}
        <span class="relative flex">
          <input class={['control h-12 text-16', !copies && 'pr-22']} autocapitalize="off" spellcheck="false" inputmode="email" required {...field} bind:value={to} />
          {#if !copies}
            <button type="button" class="absolute inset-y-0 right-0 px-4 font-medium text-blue-ink" onclick={() => (copies = true)}>{t.mailPage.cc}</button>
          {/if}
        </span>
      {/snippet}
    </Field>
    {#if copies}
      <Input label={t.mailPage.cc} bind:value={cc} inputmode="email" />
      <Input label={t.mailPage.bcc} bind:value={bcc} inputmode="email" placeholder={t.mailPage.bccHint} />
    {/if}
    <Input label={t.mailPage.subject} bind:value={subject} />
    <Field label={t.mailPage.text}>
      {#snippet children(field)}
        <textarea class="control min-h-40 py-3 text-16" required {...field} bind:value={text}></textarea>
      {/snippet}
    </Field>
    {#if files.length > 0}
      <ul class="flex flex-col gap-2">
        {#each files as one (one.key)}
          <FileRow name={one.name} bytes={one.bytes}>
            {#snippet end()}
              <IconButton icon="x" label={t.mailPage.removeFile(one.name)} size={44} onclick={() => void remove(one)} />
            {/snippet}
          </FileRow>
        {/each}
      </ul>
    {/if}
    <div class="flex">
      <RowMenu
        label={t.mailPage.addFile}
        items={[
          { name: t.mailPage.fromDevice, chosen: () => chooser!.click() },
          { name: t.mailPage.fromFiles, chosen: () => (picking = true) },
        ]}
      >
        {#snippet trigger(id)}
          <button type="button" class="flex h-11 items-center gap-2 rounded-full px-4 font-medium surface" popovertarget={id}>
            <Icon name="paperclip" size={16} />{t.mailPage.addFile}
          </button>
        {/snippet}
      </RowMenu>
      <input
        bind:this={chooser}
        class="hidden"
        type="file"
        multiple
        onchange={(event) => {
          for (const file of event.currentTarget.files ?? []) add(file.name, file.size, { file })
          event.currentTarget.value = ''
        }}
      />
    </div>
    {#if signature}
      <SwitchLine name={signature.replace(/\n+/g, ', ')} help={t.mailPage.signature} get={() => signed} set={(on) => (signed = on)} />
    {/if}
    {#if sending.failure}<Alert>{sending.failure}</Alert>{/if}
  </div>
</Dialog>

{#if picking}
  {#await shelfPick() then { default: ShelfPick }}
    <ShelfPick
      onpick={(file) => {
        add(file.name, file.bytes, { fileId: file.id })
        picking = false
      }}
      onclose={() => (picking = false)}
    />
  {/await}
{/if}
