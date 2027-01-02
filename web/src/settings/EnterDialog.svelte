<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { canCopy, copy } from '../lib/clipboard'
  import type { AccountEntry, Engine } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import OutLink from '../ui/OutLink.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** Signing an account or another tool in, on the page of its maker. */
  type Props = { id: string; engine: Engine; name: string; onclose: () => void }
  let { id, engine, name, onclose }: Props = $props()

  /** How often the server is asked how it goes. */
  const EVERY_MS = 1000

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.entry)
  const uid = $props.id()

  /** `null` when the server keeps none any more, as after it started again. */
  let entry = $state.raw<AccountEntry | null>()
  let code = $state('')

  const failure = $derived(entry === null ? 'other' : entry?.failure)
  const spent = $derived(failure === 'code' || failure === 'expired')
  const going = $derived(entry?.step === 'waiting' || entry?.step === 'checking')
  /** The page of some gives the person a code to bring back; the others give one to type there. */
  const takesCode = $derived(entry?.takesCode === true)
  const site = $derived(entry?.address ? new URL(entry.address).hostname.split('.').slice(-2).join('.') : '')
  /** What another tool gives to be taken to its site: in the address already, or by one button. */
  const toolCode = $derived(engine === 'acp' ? entry?.code : undefined)
  const carried = $derived(entry?.codeCarried === true)

  const enter = () => {
    code = ''
    entry = undefined
    void asking.run(async () => (entry = await app.ask({ type: 'accountEnter', id })))
  }
  onMount(enter)

  $effect(() => {
    if (!going && entry?.step !== 'starting') return
    // Each answer brings the next question.
    void entry
    const timer = setTimeout(() => {
      void app.ask({ type: 'accountEntry', id }).then(
        (answer) => (entry = answer),
        () => (entry = entry && { ...entry }),
      )
    }, EVERY_MS)
    return () => clearTimeout(timer)
  })

  $effect(() => {
    if (entry?.step !== 'done') return
    void app.change({ type: 'settings' }).catch(() => {})
    close()
  })

  function close() {
    void app.ask({ type: 'accountStop', id }).catch(() => {})
    onclose()
  }

  function send() {
    if (code.trim() !== '') void asking.run(async () => (entry = await app.ask({ type: 'accountCode', id, code: code.trim() })))
  }
</script>

{#snippet step(number: number, text: string, of: string)}
  <p class="flex items-center gap-3">
    <span class="flex size-6 flex-none items-center justify-center rounded-full bg-field text-13 font-semibold" aria-hidden="true">{number}</span>
    <span class="min-w-0" id={of}>{text}</span>
  </p>
{/snippet}

{#snippet given()}
  <output class="min-w-0 flex-1 text-20 font-semibold select-all">{entry?.code}</output>
{/snippet}

{#snippet page(copied?: string)}
  <OutLink
    class="ml-9"
    href={entry?.address}
    label={copied === undefined ? words.open(site) : words.copyOpen(site)}
    onclick={copied === undefined ? undefined : () => void copy(copied)}
  />
{/snippet}

<Dialog
  title={words.title(name)}
  submitLabel={takesCode && going ? words.enter : undefined}
  busy={asking.busy || entry?.step === 'checking'}
  dimmed
  onclose={close}
  onsubmit={send}
>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if failure}
      <div class="flex items-center gap-3" role="alert">
        <Icon name={more.triangleAlert} color="orange" size={32} />
        <div class="min-w-0">
          <p class="font-semibold">{spent ? words.spent : words.failed}</p>
          <p class="text-13 text-muted">
            {spent ? words.spentText : failure === 'refused' ? words.refused(engine) : words[failure as 'network' | 'missing' | 'old' | 'other']}
          </p>
        </div>
      </div>
      {#if entry?.setting}<OutLink class="self-stretch justify-center" href={entry.setting} label={words.openSetting} />{/if}
      <Button class="h-11 w-full" onclick={enter}>{words.again}</Button>
    {:else if going && entry}
      {#if takesCode}
        {@render step(1, engine === 'claude' ? words.claudeFirst : words.googleFirst, `${uid}-first`)}
        {@render page()}
        {@render step(2, words.claudeSecond, `${uid}-second`)}
        <!-- The control is as wide as what holds it: the margin is of the holder. -->
        <div class="ml-9">
          <input
            class="control h-12 max-mid:text-16"
            aria-labelledby="{uid}-second"
            placeholder={words.code}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            bind:value={code}
          />
        </div>
      {:else if toolCode !== undefined && (carried || canCopy)}
        {@render step(1, carried ? words.codeCarried : words.codePaste, `${uid}-first`)}
        <div class="ml-9 flex h-14 items-center rounded-[14px] bg-field px-4">{@render given()}</div>
        {@render page(carried ? undefined : toolCode)}
        <p class="text-13 text-muted">{words.codexNote}</p>
      {:else}
        {@render step(1, words.codexFirst, `${uid}-first`)}
        <div class="ml-9 flex h-14 items-center gap-2 rounded-[14px] bg-field pr-1.5 pl-4">
          {@render given()}
          <CopyButton text={entry.code ?? ''} size={44} />
        </div>
        {@render step(2, words.codexSecond, `${uid}-second`)}
        {@render page()}
        <p class="text-13 text-muted">{words.codexNote}</p>
      {/if}
    {:else if !asking.failure}
      <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{words.starting}</p>
    {/if}
  </div>
</Dialog>
