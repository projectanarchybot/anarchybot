<script module lang="ts">
  import { later } from '../lib/lazy'

  // Only once someone opens one.
  const fileDialog = later(() => import('./FileDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { daysBetween, timeOfDay } from '../lib/format'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { fileHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  /** What the program saw that shows what the answer says is done, or that it saw nothing. */
  type Props = { conversation: ConversationView; message: MessageView }
  let { conversation, message }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const proof = $derived(message.card!.proof!)
  const checks = $derived(proof.checks ?? [])
  /** A file the bot made, where the paper is one; a picture of a page is not listed. */
  const file = $derived(conversation.attachments.find((one) => one.id === proof.paper))
  const when = $derived(daysBetween(message.at, Date.now()) === 0 ? t.long.today(timeOfDay(message.at)) : longDay(message.at))
  let opened = $state(false)

  function open() {
    if (file && file.kind !== 'image') opened = true
    else window.open(fileHref(proof.paper!), '_blank', 'noopener')
  }

  const look = () =>
    asking.run(() => app.ask({ type: 'lookAgain', conversationId: conversation.id, messageId: message.id }))
</script>

{#if checks.length > 0 || proof.paper}
  <section class="flex max-w-105 flex-col gap-3 rounded-[22px] bg-field p-4" aria-label={t.proof.checked}>
    {#if checks.length > 0}
      <ul class="flex flex-col gap-3">
        {#each checks as line (line)}
          <li class="flex items-start gap-3">
            <span class="flex h-5 flex-none items-center text-green-ink"><Icon name="check" size={18} /></span>
            <span class="min-w-0 text-14 leading-5 [overflow-wrap:anywhere]">{line}</span>
          </li>
        {/each}
      </ul>
    {/if}
    {#if proof.paper}
      <div class="flex items-center gap-3">
        <Icon name={more.receipt} color="green" size={32} />
        <p class="min-w-0 flex-1">
          <strong class="block truncate text-14 font-semibold">{t.proof.paper}</strong>
          <span class="block truncate text-13 text-muted">{when}</span>
        </p>
        <Button class="h-11 px-4.5" onclick={open}>{t.proof.open}</Button>
      </div>
    {/if}
  </section>
{/if}

{#snippet side(id: string, name: string)}
  <figure class="flex min-w-0 flex-col gap-2">
    <a href={fileHref(id)} target="_blank" rel="noopener">
      <img class="h-28 w-full rounded-[14px] bg-field object-cover object-top" src={fileHref(id)} alt={name} loading="lazy" />
    </a>
    <figcaption class="text-13 text-muted">{name}</figcaption>
  </figure>
{/snippet}

{#if proof.before && proof.after}
  <div class="grid max-w-105 grid-cols-2 gap-2.5">
    {@render side(proof.before, t.proof.before)}
    {@render side(proof.after, t.proof.after)}
  </div>
{/if}

{#if proof.unchecked}
  <p class="flex h-6 items-center self-start rounded-full bg-orange-soft px-2.5 text-12 font-semibold text-orange-ink">{t.proof.unchecked}</p>
  {#if proof.again}
    <p class="text-13 text-muted" role="status">{t.proof.asked}</p>
  {:else if app.participates}
    <Button class="h-11 self-start px-4" inert={asking.busy} onclick={() => void look()}>{t.proof.again}</Button>
  {/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{/if}

{#if opened && file}
  {#await fileDialog() then { default: FileDialog }}<FileDialog name={file.name} url={fileHref(file.id)} title={t.proof.paper} onclose={() => (opened = false)} />{/await}
{/if}
