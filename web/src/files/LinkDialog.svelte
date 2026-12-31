<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { canCopy, copy } from '../lib/clipboard'
  import { computerSaid } from '../lib/computer'
  import { timeOfDay } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { FileThing, SentLink } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyField from '../ui/CopyField.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import SecretInput from '../ui/SecretInput.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { dayWord } from './describe'

  type Props = { thing: FileThing; onclose: () => void }
  let { thing, onclose }: Props = $props()

  const DAY_MS = 86_400_000
  /** How long a link may last, in days; zero does not end. */
  const LASTS = [1, 7, 30, 0]

  const app = useApp()
  const doing = new Asking()
  const known = latest(() => () => app.ask({ type: 'fileLink', ...thing }))

  /** What the last change answered, which is newer than what was asked on opening. */
  let answered = $state.raw<{ link?: SentLink }>()
  const link = $derived(answered ? answered.link : known.value?.link)
  const linkable = $derived(known.value?.linkable !== false)

  /** What is left of a link is told by the shortest choice that holds it. */
  const left = $derived(link?.until === undefined ? 0 : (LASTS.find((days) => days !== 0 && link.until! - Date.now() <= days * DAY_MS) ?? 30))
  let chosenDays = $state('7')
  const days = $derived(link ? String(left) : chosenDays)

  let wantsPassword = $state<boolean>()
  const asks = $derived(wantsPassword ?? link?.password ?? false)
  let password = $state('')
  /** Shown where it could not be copied, to be selected. */
  let toSelect = $state<string>()
  let copied = $state(false)

  async function send(change: { days?: number; password?: string }): Promise<SentLink | undefined> {
    let sent: SentLink | undefined
    await doing.run(async () => {
      const state = await app.ask({ type: 'linkFile', ...thing, ...change })
      answered = state
      sent = state.link
    })
    return sent
  }

  function choose(chosen: string) {
    chosenDays = chosen
    if (link) void send({ days: Number(chosen) })
  }

  function ask(wanted: boolean) {
    wantsPassword = wanted
    if (!wanted) password = ''
    if (!wanted && link?.password) void send({ password: '' })
  }

  /** Makes the link when there is none yet, so that looking at this dialog never opens anything to anyone. */
  async function copyLink() {
    copied = false
    const made = link ?? (await send({ days: Number(chosenDays), password: asks ? password : undefined }))
    if (!made) return
    copied = canCopy && (await copy(made.link))
    toSelect = copied ? undefined : made.link
  }

  async function end() {
    copied = false
    toSelect = undefined
    wantsPassword = false
    password = ''
    if (await doing.run(() => app.ask({ type: 'unlinkFile', ...thing }))) answered = {}
  }
</script>

<Dialog
  title={thing.folder ? t.shelf.linkOfFolder : t.shelf.linkOfFile}
  width={420}
  submitLabel={linkable ? (copied ? t.livePages.copied : t.shelf.copyLink) : undefined}
  cancelLabel={t.close}
  busy={doing.busy}
  dimmed
  {onclose}
  onsubmit={copyLink}
>
  {#if !linkable}
    <p class="text-muted">{t.livePages.onlyHere(computerSaid(app.workspace).in)}</p>
  {:else}
    <div class="flex flex-col gap-3">
      <div class="flex flex-col gap-1.5">
        <span class="font-medium">{t.livePages.validFor}</span>
        <Segmented
          fill
          tight
          label={t.livePages.validFor}
          options={LASTS.map((count) => ({ value: String(count), label: count === 0 ? t.shelf.forever : t.livePages.days(count) }))}
          bind:value={() => days, choose}
        />
        {#if link?.until !== undefined}<p class="text-13 text-muted">{t.livePages.until(longDay(link.until))}</p>{/if}
      </div>
      <SwitchLine name={t.shelf.askPassword} help={t.shelf.askPasswordHelp} largerHelp get={() => asks} set={ask} />
      {#if asks}
        <Field label={t.livePages.password}>
          {#snippet children(field)}
            <SecretInput
              {field}
              maxlength={128}
              required={!link?.password}
              placeholder={link?.password ? '••••••' : undefined}
              onchange={() => void (link && password !== '' && send({ password }))}
              bind:value={password}
            />
          {/snippet}
        </Field>
      {/if}
      {#if link}
        <div class="flex min-h-15 items-center gap-3 rounded-2xl bg-field px-3 py-2">
          <Icon name={more.eye} color="blue" size={36} />
          <span class="min-w-0 flex-1">
            <span class="block leading-5 font-semibold">{t.shelf.openedTimes(link.opened)}</span>
            {#if link.openedAt !== undefined}
              <span class="block text-13 leading-4.5 text-muted">{t.shelf.lastOpened(`${dayWord(link.openedAt, Date.now())}, ${timeOfDay(link.openedAt)}`)}</span>
            {/if}
          </span>
          <Button class="h-10 flex-none px-4 max-mid:h-11" disabled={doing.busy} onclick={() => void end()}>{t.shelf.endLink}</Button>
        </div>
      {/if}
      {#if toSelect}<CopyField value={toSelect} text={toSelect} label={t.livePages.copy} aria-label={t.livePages.link} />{/if}
    </div>
  {/if}
  {#if doing.failure ?? known.failure}<Alert class="mt-3">{doing.failure ?? known.failure}</Alert>{/if}
  <p class="sr-only" role="status">{copied ? t.livePages.copied : ''}</p>
</Dialog>
