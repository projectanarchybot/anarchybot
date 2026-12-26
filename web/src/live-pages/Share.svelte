<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import { longDay } from '../lib/page-format'
  import type { LivePage } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import SecretInput from '../ui/SecretInput.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  type Props = { page: LivePage; onclose: () => void }
  let { page, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const doing = new Asking()
  const titleId = $props.id()

  /** The address just made: the server keeps no copy that could be read back. */
  let made = $state<string>()
  let password = $state('')
  let days = $state('7')
  let copied = $state(false)
  const on = $derived(page.link !== undefined || made !== undefined)
  /** Only secure pages may write to the clipboard. */
  const canCopy = 'clipboard' in navigator

  async function link(typed?: string) {
    copied = false
    await doing.run(async () => {
      const address = await app.ask({ type: 'linkPage', id: page.id, days: Number(days), password: typed })
      made = address ?? made
    })
  }

  async function off() {
    made = undefined
    await doing.run(() => app.ask({ type: 'unlinkPage', id: page.id }))
  }

  async function renew() {
    await off()
    await link(password || undefined)
  }

  async function copy() {
    await navigator.clipboard.writeText(made!)
    copied = true
  }
</script>

<!-- A link only to look, off until asked for. -->
<Modal labelledby={titleId} width={420} {onclose}>
  <div class="flex min-h-0 flex-col gap-3 overflow-y-auto p-6">
    <h2 class="text-20 font-semibold" id={titleId}>{t.livePages.shareTitle}</h2>
    {#if !page.linkable}<p class="text-muted">{t.livePages.onlyHere(computer.in)}</p>{/if}
    <SwitchLine
      roomy
      name={t.livePages.linkSwitch}
      help={t.livePages.linkHelp}
      disabled={!page.linkable && !on}
      get={() => on}
      set={(wanted) => void (wanted ? link(password || undefined) : off())}
    />
    {#if on}
      {#if made}
        <div class="flex h-12 items-center gap-2 rounded-[14px] border border-outline bg-field pr-1 pl-4">
          <input class="min-w-0 flex-1 truncate bg-transparent outline-none max-mid:text-16" readonly aria-label={t.livePages.link} value={made} onfocus={(event) => event.currentTarget.select()} />
          {#if canCopy}<IconButton icon={more.copy} label={t.livePages.copy} size={44} onclick={copy} />{/if}
        </div>
      {:else}
        <p class="text-13 text-muted">{t.livePages.hidden}</p>
        <Button class="h-11 self-start px-4" onclick={renew}>{t.livePages.renew}</Button>
      {/if}
      <Field label={t.livePages.password}>
        {#snippet children(field)}
          <SecretInput {field} maxlength={128} onchange={() => void link(password)} placeholder={page.link?.password ? '••••••' : t.livePages.noPassword} bind:value={password} />
        {/snippet}
      </Field>
      <div class="flex flex-col gap-1.5">
        <span class="font-medium">{t.livePages.validFor}</span>
        <Segmented
          fill
          label={t.livePages.validFor}
          options={[1, 7, 30].map((count) => ({ value: String(count), label: t.livePages.days(count) }))}
          bind:value={
            () => days,
            (chosen) => {
              days = chosen
              void link()
            }
          }
        />
      </div>
      {#if page.link && !made}<p class="text-13 text-muted">{t.livePages.until(longDay(page.link.until))}</p>{/if}
    {/if}
    <p class="text-13 text-muted">{t.livePages.shareNote}</p>
    {#if doing.failure}<Alert>{doing.failure}</Alert>{/if}
    <p class="sr-only" role="status">{copied ? t.livePages.copied : ''}</p>
    <div class="flex justify-end gap-2 pt-2">
      <Button look="quiet" class="h-11 px-4" onclick={onclose}>{t.close}</Button>
      {#if made && canCopy}<Button look="strong" class="h-11 px-4.5" onclick={copy}>{copied ? t.livePages.copied : t.livePages.copy}</Button>{/if}
    </div>
  </div>
</Modal>
