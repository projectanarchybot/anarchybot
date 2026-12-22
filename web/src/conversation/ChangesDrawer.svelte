<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion'
  import { fade, fly } from 'svelte/transition'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { Changes, DiffLine } from '../lib/protocol'
  import { t } from '../lib/texts'
  import ActionButton from '../ui/ActionButton.svelte'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import ChangeMeter from '../ui/ChangeMeter.svelte'
  import Icon from '../ui/Icon.svelte'
  import CodeLines from './CodeLines.svelte'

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
  let whole = $state.raw<Record<string, DiffLine[]>>({})
  let showWhole = $state(false)
  let asked = $state(false)

  const phase = $derived(!changes.approvalMessageId ? 'done' : asked ? 'busy' : 'idle')

  async function openWhole() {
    showWhole = true
    const missing = changes.files.filter((file) => !whole[file.path])
    const loaded = await Promise.all(
      missing.map(async (file) => [file.path, await app.wholeFile(conversation, file.path)] as const),
    )
    whole = { ...whole, ...Object.fromEntries(loaded) }
  }

  function authorize() {
    if (!changes.approvalMessageId) return
    asked = true
    app.answer(conversation, changes.approvalMessageId, 'once')
  }

  function modal(dialog: HTMLDialogElement) {
    dialog.showModal()
    return () => {
      // Closing gives the focus back to where it was.
      dialog.close()
      onclosed()
    }
  }
</script>

{#snippet number(label: string, value: string, color: string)}
  <div class="flex flex-1 flex-col gap-1 rounded-[18px] border border-line bg-panel p-4">
    <dt class="text-13 text-muted">{label}</dt>
    <dd class={['text-28 font-semibold tabular-nums', color]}>{value}</dd>
  </div>
{/snippet}

{#snippet choice(label: string, on: boolean, onclick: () => void)}
  <button
    type="button"
    class={['h-9 rounded-full px-4 font-medium', on ? 'bg-thumb shadow-[0_1px_3px_#0000001f]' : 'text-muted']}
    aria-pressed={on}
    {onclick}>{label}</button
  >
{/snippet}

<dialog
  class="fixed inset-0 m-0 size-full max-h-none max-w-none overflow-hidden bg-transparent text-ink backdrop:bg-transparent"
  aria-labelledby="changes-title"
  {@attach modal}
  oncancel={(event) => {
    event.preventDefault()
    onclose()
  }}
>
  <button type="button" class="absolute inset-0 cursor-default bg-veil" tabindex="-1" aria-hidden="true" transition:fade={{ duration }} onclick={onclose}
  ></button>

  <div
    class="absolute inset-y-3 right-3 flex w-[620px] max-w-[calc(100%-24px)] flex-col overflow-hidden rounded-[24px] border border-line bg-panel shadow-[0_24px_64px_#00000040] max-mid:inset-0 max-mid:w-full max-mid:max-w-none max-mid:rounded-none max-mid:border-0 max-mid:bg-window"
    transition:fly={{ x: 640, duration, opacity: 1 }}
  >
    <header class="flex flex-none items-center gap-3.5 px-6 pt-6 pb-4.5 max-mid:gap-2.5 max-mid:px-3 max-mid:pt-2 max-mid:pb-2">
      {#if narrow.current}
        <button type="button" class="flex size-11 flex-none items-center justify-center rounded-full" aria-label={t.back} onclick={onclose}>
          <Icon name="chevronLeft" size={22} />
        </button>
      {:else}
        <AgentBadge agent={author} size={44} />
      {/if}
      <div class="min-w-0 flex-1">
        <h2 class="truncate text-20 font-semibold max-mid:text-18" id="changes-title">{t.changesOf(author.name)}</h2>
        <p class="truncate text-13 text-muted">
          {narrow.current ? changes.branch : t.branchIn(changes.branch, app.workspace?.project.name ?? '')}
        </p>
      </div>
      {#if !narrow.current}
        <button
          type="button"
          class="flex size-10 flex-none items-center justify-center rounded-full border border-line"
          aria-label={t.close}
          title={t.close}
          onclick={onclose}
        >
          <Icon name="x" />
        </button>
      {:else if changes.testsPassed !== undefined}
        <span class="flex h-6.5 flex-none items-center rounded-full bg-green-soft px-2.5 text-12 font-medium text-green-ink">
          {t.testsPassedCount(changes.testsPassed)}
        </span>
      {/if}
    </header>

    <div class="flex min-h-0 flex-1 flex-col gap-4.5 overflow-y-auto px-6 pb-6 max-mid:gap-4 max-mid:px-4">
      {#if narrow.current}
        <p class="flex gap-3 text-34 font-semibold tabular-nums" aria-label={t.addedRemoved(added, removed)}>
          <span class="text-green-ink">+{added}</span><span class="text-red-ink">−{removed}</span>
        </p>
      {:else}
        <dl class="flex gap-3">
          {@render number(t.linesIn, `+${added}`, 'text-green-ink')}
          {@render number(t.linesOut, `−${removed}`, 'text-red-ink')}
          {#if changes.testsPassed !== undefined}{@render number(t.testsPassed, String(changes.testsPassed), '')}{/if}
        </dl>
        <div class="flex items-center">
          <div class="flex gap-0.5 rounded-full bg-field p-1">
            {@render choice(t.onlyChanged, !showWhole, () => (showWhole = false))}
            {@render choice(t.wholeFile, showWhole, () => void openWhole())}
          </div>
          <span class="flex-1 text-right text-13 text-muted">{t.files(changes.files.length)}</span>
        </div>
      {/if}

      {#each changes.files as file (file.path)}
        <section class="flex-none overflow-hidden rounded-[18px] border border-line bg-panel">
          <h3 class="flex h-13 items-center gap-2.5 px-4 font-medium">
            <Icon name="fileCode" class="text-muted" />
            <span class="min-w-0 flex-1 truncate" title={file.path}>{file.path}</span>
            <ChangeMeter added={file.added} removed={file.removed} />
          </h3>
          <CodeLines label={file.path} lines={(showWhole ? whole[file.path] : undefined) ?? file.lines} />
        </section>
      {/each}

      {#each changes.reviews as review, index (index)}
        {@const reviewer = app.agent(review.agentId)}
        <div class="flex items-start gap-3">
          <AgentBadge agent={reviewer} size={32} />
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
      <span class="flex-1 text-13 text-muted max-mid:hidden" role="status">{phase === 'done' ? t.sent : t.notSent}</span>
      <button
        type="button"
        class="h-10 rounded-full border border-line bg-panel px-4.5 font-medium max-mid:h-12 max-mid:flex-1"
        onclick={() => onaskchange(author.name)}
      >
        {t.askChange}
      </button>
      <ActionButton
        label={t.authorizeSend}
        busyLabel={t.sendingAnswer}
        doneLabel={t.authorized}
        {phase}
        class="h-10 px-4.5 max-mid:h-12 max-mid:flex-1 max-mid:[--half:24px]"
        onclick={authorize}
      />
    </footer>
  </div>
</dialog>
