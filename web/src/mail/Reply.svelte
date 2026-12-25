<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { MailDraft } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Meanwhile from '../ui/Meanwhile.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import FileRow from './FileRow.svelte'
  import { addressOf, CHASE_DAYS, nameOf } from './groups'

  type Props = { draft: MailDraft; onsent: () => void }
  let { draft, onsent }: Props = $props()

  const app = useApp()
  const sending = new Asking()
  // Pressing Send leaves the box first, which saves: the sending waits for that instead of being refused by it.
  const keeping = new Asking()
  let saving: Promise<unknown> | undefined
  let kept: MailDraft | undefined

  /** What the person typed, and over which version of the draft. */
  let edited = $state.raw<{ text: string; over: number }>()
  /** The version a bot was asked to write again. */
  let asked = $state<number>()
  let dropping = $state(false)

  const text = $derived(edited?.text ?? draft.text)
  const conflict = $derived(edited !== undefined && edited.over !== draft.changedAt && edited.text !== draft.text)
  const bot = $derived(draft.agentId === undefined ? undefined : app.agent(draft.agentId))
  const writing = $derived(asked === draft.changedAt)
  const reply = $derived(draft.answers !== undefined)

  /** Why it did not go, when it was its time. */
  const failed = $derived(app.workspace?.mailLeaving?.find((one) => one.id === draft.id)?.failed)
  const first = $derived(nameOf(draft.to[0] ?? ''))
  const all = $derived(draft.cc.length > 0)

  const put = (words: string, cc?: string[]) => app.ask({ type: 'putMailDraft', draft: { id: draft.id, text: words, cc } })

  function answer(who: 'one' | 'all') {
    saving = keeping.run(async () => (kept = await put(text, who === 'all' ? draft.everyone : [])))
  }

  function keep() {
    if (!conflict && text !== draft.text) saving = keeping.run(async () => (kept = await put(text)))
  }

  async function send() {
    const sent = await sending.run(async () => {
      await saving
      // What goes is what is on the screen.
      const newest = kept && kept.changedAt > draft.changedAt ? kept : draft
      const seen = newest.text === text ? newest : await put(text)
      await app.ask({ type: 'sendMailDraft', id: draft.id, changedAt: seen.changedAt, ...(!reply && { chaseDays: CHASE_DAYS }) })
    })
    if (sent) onsent()
  }

  async function drop() {
    dropping = false
    if (await sending.run(() => app.ask({ type: 'removeMailDraft', id: draft.id }))) onsent()
  }

  function ask(words: (name: string, id: string) => string) {
    asked = draft.changedAt
    edited = undefined
    app.say(draft.conversationId!, words(bot!.name, draft.id))
  }
</script>

<div class="flex min-h-0 flex-col gap-4 max-mid:gap-3">
  <div class="flex items-center gap-3">
    {#if bot}<Bot agent={bot} size={36} state={writing ? 'thinking' : 'waiting'} />{/if}
    <div class="min-w-0 flex-1">
      <p class="font-semibold">{bot ? t.mailPage.wrote(bot.name) : t.mailPage.yours}</p>
      <p class="truncate text-13 text-muted">
        {all ? t.mailPage.andMore(first, draft.cc.length + draft.to.length - 1) : t.mailPage.to(draft.to.map(addressOf).join(', '))}
      </p>
    </div>
  </div>
  {#if !reply}<p class="truncate text-13 text-muted">{draft.subject}</p>{/if}
  {#if conflict}
    <Meanwhile
      note={t.mailPage.changedNote}
      label={t.mailPage.text}
      theirs={draft.text}
      mine={text}
      onkeep={() => (edited = { text, over: draft.changedAt })}
      ontake={() => (edited = undefined)}
    />
  {/if}
  <textarea
    class="field-sizing-content max-h-[40vh] w-full flex-none resize-none rounded-[18px] border border-outline bg-card p-4 text-15 leading-6 max-mid:p-3.5 max-mid:text-16"
    aria-label={t.mailPage.text}
    readonly={!app.participates}
    bind:value={() => text, (next) => (edited = { text: next, over: edited?.over ?? draft.changedAt })}
    onchange={keep}></textarea>
  {#if draft.files.length > 0}
    <ul class="flex flex-col gap-2">
      {#each draft.files as file (file.seq)}
        <FileRow name={file.name} bytes={file.bytes}>
          {#snippet end()}
            {#if app.participates}
              <IconButton
                icon="x"
                label={t.mailPage.removeFile(file.name)}
                size={44}
                onclick={() => void keeping.run(() => app.ask({ type: 'removeMailDraftFile', id: draft.id, seq: file.seq }))}
              />
            {/if}
          {/snippet}
        </FileRow>
      {/each}
    </ul>
  {/if}
  {#if failed}<Alert>{t.mailPage.why[failed]}</Alert>{/if}
  {#if app.participates && draft.everyone.length > 0}
    <Segmented
      label={t.mailPage.replyWho}
      options={[
        { value: 'one', label: t.mailPage.onlyTo(first) },
        { value: 'all', label: t.mailPage.everyone(draft.everyone.length + 1) },
      ]}
      bind:value={() => (all ? 'all' : 'one'), answer}
      fill
    />
  {/if}
  {#if writing}<p class="text-13 text-muted" role="status">{t.mailPage.writing(bot!.name)}</p>{/if}
  {#if sending.failure || keeping.failure}<Alert>{sending.failure ?? keeping.failure}</Alert>{/if}
  {#if app.participates}
    {#if bot && draft.conversationId}
      <div class="flex gap-2">
        <Button class="flex h-11 items-center gap-2 px-4" onclick={() => ask(t.mailPage.askShorter)}>
          <Icon name={more.minus} size={16} />{t.mailPage.shorter}
        </Button>
        <Button class="flex h-11 items-center gap-2 px-4" onclick={() => ask(t.mailPage.askFormal)}>
          <Icon name={more.smile} size={16} />{t.mailPage.formal}
        </Button>
      </div>
    {/if}
    <div class="flex gap-2">
      <Button class="h-12 flex-1" onclick={() => (dropping = true)}>{reply ? t.mailPage.drop : t.mailPage.discard}</Button>
      <Button look="strong" class="h-12 flex-1" aria-busy={sending.busy} disabled={conflict || text.trim() === ''} onclick={() => void send()}>
        {t.mailPage.send}
      </Button>
    </div>
  {/if}
</div>

{#if dropping}
  <Confirm
    icon="trash"
    title={t.mailPage.dropTitle}
    text={t.mailPage.dropText}
    confirmLabel={t.mailPage.dropConfirm}
    onconfirm={() => void drop()}
    oncancel={() => (dropping = false)}
  />
{/if}
