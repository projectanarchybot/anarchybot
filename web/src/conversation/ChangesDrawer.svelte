<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion'
  import { fade, fly } from 'svelte/transition'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { Changes, DiffLine } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { t } from '../lib/page-texts'
  import ActionButton from '../ui/ActionButton.svelte'
  import Bot from '../ui/Bot.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import ChangeMeter from '../ui/ChangeMeter.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import IconButton from '../ui/IconButton.svelte'
  import LineCount from '../ui/LineCount.svelte'
  import { modal } from '../ui/modal'
  import Segmented from '../ui/Segmented.svelte'
  import Tag from '../ui/Tag.svelte'
  import CodeLines from './CodeLines.svelte'
  import FileName from './FileName.svelte'

  type Props = {
    conversation: ConversationView
    changes: Changes
    added: number
    removed: number
    onclose: () => void
    /** The drawer left the screen and gave the focus back. */
    onclosed: () => void
    onaskchange: (agentName: string) => void
  }
  let { conversation, changes, added, removed, onclose, onclosed, onaskchange }: Props = $props()

  const app = useApp()
  const author = $derived(app.agent(changes.agentId))
  const duration = $derived(prefersReducedMotion.current ? 0 : 200)

  /** Whole files are asked for only when the person wants them. */
  let whole = $state.raw<Record<string, DiffLine[] | undefined>>({})
  let showWhole = $state(false)
  let asked = $state(false)
  let failure = $state<string | undefined>()
  /** The request to send these changes, while it waits. */
  const request = $derived(changes.approvalMessageId ? conversation.message(changes.approvalMessageId)?.approval : undefined)

  /** Whether sending these changes is, or was here, being asked. */
  const asking = $derived(changes.approvalMessageId !== undefined || asked)
  const phase = $derived(!changes.approvalMessageId ? 'done' : asked ? 'busy' : 'idle')

  /** Read when asked for, and again when the changes are. */
  $effect(() => {
    const files = changes.files
    if (!showWhole) return
    void Promise.all(
      files.filter((file) => !file.opaque).map(async (file) => [file.path, await app.wholeFile(conversation, file.path)] as const),
    ).then((loaded) => (whole = Object.fromEntries(loaded)))
  })

  function authorize() {
    if (!request) return
    asked = true
    failure = undefined
    app.ask({ type: 'answer', approvalId: request.id, answer: 'once' }).catch((error: unknown) => {
      asked = false
      failure = why(error)
    })
  }

  function drawer(dialog: HTMLDialogElement) {
    const close = modal(dialog)
    return () => {
      close()
      onclosed()
    }
  }
</script>

{#snippet number(label: string, value: string, color: string)}
  <div class="flex flex-1 flex-col gap-1 rounded-[18px] surface p-4">
    <dt class="text-13 text-muted">{label}</dt>
    <dd class={['text-28 font-semibold tabular-nums', color]}>{value}</dd>
  </div>
{/snippet}

<dialog
  class="fixed inset-0 m-0 size-full max-h-none max-w-none overflow-hidden bg-transparent text-ink backdrop:bg-transparent"
  aria-labelledby="changes-title"
  {@attach drawer}
  oncancel={(event) => {
    event.preventDefault()
    onclose()
  }}
>
  <button type="button" class="absolute inset-0 cursor-default bg-veil" tabindex="-1" aria-hidden="true" transition:fade={{ duration }} onclick={onclose}
  ></button>

  <div
    class="absolute inset-y-3 right-3 flex w-[620px] max-w-[calc(100%-24px)] flex-col overflow-hidden rounded-[24px] surface shadow-[0_24px_64px_#00000040] max-mid:inset-0 max-mid:w-full max-mid:max-w-none max-mid:rounded-none max-mid:border-0 max-mid:bg-window"
    transition:fly={{ x: 640, duration, opacity: 1 }}
  >
    <header class="flex flex-none items-center gap-3.5 px-6 pt-6 pb-4.5 max-mid:gap-2.5 max-mid:px-3 max-mid:pt-2 max-mid:pb-2">
      {#if narrow.current}
        <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={onclose} />
      {:else}
        <Bot agent={author} size={44} />
      {/if}
      <div class="min-w-0 flex-1">
        <h2 class="truncate text-20 font-semibold max-mid:text-18" id="changes-title">{t.changesOf(author.name)}</h2>
        <p class="truncate text-13 text-muted">
          {narrow.current ? changes.branch : t.branchIn(changes.branch, app.workspace?.project?.name ?? '')}
        </p>
      </div>
      {#if !narrow.current}
        <IconButton icon="x" label={t.close} look="outline" onclick={onclose} />
      {:else if changes.testsPassed !== undefined}
        <Tag tone="green">{t.testsPassedCount(changes.testsPassed)}</Tag>
      {/if}
    </header>

    <div class="flex min-h-0 flex-1 flex-col gap-4.5 overflow-y-auto px-6 pb-6 max-mid:gap-4 max-mid:px-4">
      {#if narrow.current}
        <LineCount {added} {removed} class="gap-3 text-34 font-semibold" />
      {:else}
        <dl class="flex gap-3">
          {@render number(t.linesIn, `+${added}`, 'text-green-ink')}
          {@render number(t.linesOut, `−${removed}`, 'text-red-ink')}
          {#if changes.testsPassed !== undefined}{@render number(t.testsPassed, String(changes.testsPassed), '')}{/if}
        </dl>
        <div class="flex items-center">
          <Segmented
            label={t.changes}
            options={[
              { value: 'changed', label: t.onlyChanged },
              { value: 'whole', label: t.wholeFile },
            ]}
            bind:value={() => (showWhole ? 'whole' : 'changed'), (view) => (showWhole = view === 'whole')}
          />
          <span class="flex-1 text-right text-13 text-muted">{t.files(changes.files.length)}</span>
        </div>
      {/if}

      {#each changes.files as file (file.path)}
        <section class="flex-none overflow-hidden rounded-[18px] surface">
          <h3 class="flex h-13 items-center gap-2.5 px-4 font-medium">
            <Icon name={more.fileCode} class="text-muted" />
            <FileName {file} />
            <ChangeMeter added={file.added} removed={file.removed} />
          </h3>
          {#if file.opaque || file.lines.length === 0}
            <p class="border-t border-line px-4 py-3 text-13 text-muted">{file.opaque ? t.notOpened : t.noLines}</p>
          {:else}
            <CodeLines label={file.path} lines={(showWhole ? whole[file.path] : undefined) ?? file.lines} />
          {/if}
        </section>
      {/each}

      {#if failure}<Alert>{failure}</Alert>{/if}

      {#each changes.reviews ?? [] as review, index (index)}
        {const reviewer = $derived(app.agent(review.agentId))}
        <div class="flex items-start gap-3">
          <Bot agent={reviewer} size={32} />
          <div class="min-w-0 flex-1 rounded-[18px] bg-field px-4 py-3 max-mid:bg-panel">
            <h3 class="font-semibold">{reviewer.name}</h3>
            <p>{review.text}</p>
          </div>
        </div>
      {/each}
    </div>

    <footer
      class="flex flex-none items-center gap-2 border-t border-line px-6 py-5 max-mid:border-0 max-mid:px-4 max-mid:pt-3 max-mid:pb-[max(16px,env(safe-area-inset-bottom))]"
    >
      <span class="flex-1 text-13 text-muted max-mid:hidden" role="status">
        {#if asking}{phase === 'done' ? t.sent : t.notSent}{/if}
      </span>
      {#if app.participates}
        <Button class="h-10 px-4.5 max-mid:h-12 max-mid:flex-1" onclick={() => onaskchange(author.name)}>{t.askChange}</Button>
      {/if}
      {#if asking}
        <ActionButton
          label={t.authorizeSend}
          busyLabel={t.sendingAnswer}
          doneLabel={t.answers.once}
          {phase}
          class="h-10 px-4.5 max-mid:h-12 max-mid:flex-1 max-mid:[--half:24px]"
          onclick={authorize}
        />
      {/if}
    </footer>
  </div>
</dialog>
