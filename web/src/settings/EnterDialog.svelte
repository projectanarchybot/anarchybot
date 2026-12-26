<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { AccountEntry, AccountInfo } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineNames } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'

  /** Signing one account in, on the page of its maker. */
  type Props = { account: AccountInfo; onclose: () => void }
  let { account, onclose }: Props = $props()

  /** How often the server is asked how it goes. */
  const EVERY_MS = 1000

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.entry)
  const id = $props.id()

  /** `null` when the server keeps none any more, as after it started again. */
  let entry = $state.raw<AccountEntry | null>()
  let code = $state('')

  const failure = $derived(entry === null ? 'other' : entry?.failure)
  const spent = $derived(failure === 'code' || failure === 'expired')
  const going = $derived(entry?.step === 'waiting' || entry?.step === 'checking')
  /** Claude takes a code from the person; Codex gives one to type on its page. */
  const takesCode = $derived(account.engine === 'claude')
  const site = $derived(entry?.address ? new URL(entry.address).hostname.split('.').slice(-2).join('.') : '')

  const enter = () => {
    code = ''
    entry = undefined
    void asking.run(async () => (entry = await app.ask({ type: 'accountEnter', id: account.id })))
  }
  onMount(enter)

  $effect(() => {
    if (!going && entry?.step !== 'starting') return
    // Each answer brings the next question.
    void entry
    const timer = setTimeout(() => {
      void app.ask({ type: 'accountEntry', id: account.id }).then(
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
    void app.ask({ type: 'accountStop', id: account.id }).catch(() => {})
    onclose()
  }

  function send() {
    if (code.trim() !== '') void asking.run(async () => (entry = await app.ask({ type: 'accountCode', id: account.id, code: code.trim() })))
  }
</script>

{#snippet step(number: number, text: string, of: string)}
  <p class="flex items-center gap-3">
    <span class="flex size-6 flex-none items-center justify-center rounded-full bg-field text-13 font-semibold" aria-hidden="true">{number}</span>
    <span class="min-w-0" id={of}>{text}</span>
  </p>
{/snippet}

{#snippet page()}
  <a
    class="surface ml-9 flex h-11 items-center gap-2 self-start rounded-full px-4 font-medium"
    href={entry?.address}
    target="_blank"
    rel="noopener noreferrer"
  >
    {words.open(site)}<Icon name={more.arrowUpRight} size={16} />
  </a>
{/snippet}

<Dialog
  title={words.title(engineNames[account.engine])}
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
            {spent ? words.spentText : failure === 'refused' ? words.refused(account.engine) : words[failure as 'network' | 'missing' | 'old' | 'other']}
          </p>
        </div>
      </div>
      <Button class="h-11 w-full" onclick={enter}>{words.again}</Button>
    {:else if going && entry}
      {#if takesCode}
        {@render step(1, words.claudeFirst, `${id}-first`)}
        {@render page()}
        {@render step(2, words.claudeSecond, `${id}-second`)}
        <!-- The control is as wide as what holds it: the margin is of the holder. -->
        <div class="ml-9">
          <input
            class="control h-12 max-mid:text-16"
            aria-labelledby="{id}-second"
            placeholder={words.code}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            bind:value={code}
          />
        </div>
      {:else}
        {@render step(1, words.codexFirst, `${id}-first`)}
        <div class="ml-9 flex h-14 items-center gap-2 rounded-[14px] bg-field pr-1.5 pl-4">
          <output class="min-w-0 flex-1 text-20 font-semibold select-all">{entry.code}</output>
          <CopyButton text={entry.code ?? ''} size={44} />
        </div>
        {@render step(2, words.codexSecond, `${id}-second`)}
        {@render page()}
        <p class="text-13 text-muted">{words.codexNote}</p>
      {/if}
    {:else if !asking.failure}
      <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{words.starting}</p>
    {/if}
  </div>
</Dialog>
