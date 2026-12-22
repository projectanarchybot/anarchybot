<script lang="ts">
  import { tick } from 'svelte'
  import MentionField from '../conversation/MentionField.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { takesFiles } from '../lib/files'
  import type { Agent, Subject } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { icons, type IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'

  /** `suggests` shows the three beginnings of a request under the box. */
  type Props = { assistant: Agent; subjects: Subject[]; suggests: boolean }
  let { assistant, subjects, suggests }: Props = $props()

  const app = useApp()

  type Suggestion = 'reminder' | 'expense' | 'week' | 'shopping' | 'reply' | 'medicine' | 'trip' | 'study' | 'news'
  const icon: Record<Suggestion, IconSource> = {
    reminder: more.bell,
    expense: more.receipt,
    week: more.calendar,
    shopping: more.shoppingBasket,
    reply: more.mail,
    medicine: more.heartPulse,
    trip: more.plane,
    study: icons.bookOpen,
    news: more.newspaper,
  }
  const bySubject: Record<Subject, Suggestion> = {
    agenda: 'reminder',
    money: 'expense',
    home: 'shopping',
    email: 'reply',
    health: 'medicine',
    travel: 'trip',
    studies: 'study',
    news: 'news',
  }
  /** Those of what the person chose first, filled up with what serves anyone. */
  const suggested = $derived(
    [...new Set<Suggestion>([...subjects.map((subject) => bySubject[subject]), 'reminder', 'expense', 'week'])].slice(0, 3),
  )

  let field = $state<HTMLTextAreaElement>()
  let picker = $state<HTMLInputElement>()
  let files = $state.raw<File[]>([])
  /** Others called with `@`. */
  let called = $state.raw<string[]>([])

  const add = $derived(app.canAttach ? (more: Iterable<File>) => (files = [...files, ...more]) : undefined)

  function send() {
    if (app.startConversation([assistant.id, ...called], { files })) {
      files = []
      called = []
    } else field?.focus()
  }

  async function startWith(text: string) {
    app.newRequest = text
    await tick()
    field?.focus()
    field?.setSelectionRange(text.length, text.length)
  }
</script>

<div class="flex flex-none flex-col gap-3" {@attach takesFiles(add)}>
  {#if app.createRefused}<Alert>{t.notStarted(t.refusal[app.createRefused])}</Alert>{/if}
  <form
    class="relative flex min-h-16 items-center gap-2.5 rounded-[32px] bg-card p-2.5 shadow-[0_6px_20px_#0000000f] outline-1 -outline-offset-1 outline-outline focus-within:outline-2 focus-within:-outline-offset-2 focus-within:outline-blue"
    aria-label={t.home.ask}
    onsubmit={(event) => {
      event.preventDefault()
      send()
    }}
  >
    <IconButton icon="plus" label={t.home.addFile} size={44} disabled={!add} onclick={() => picker?.click()} />
    <MentionField
      class="my-2.5 max-h-40 min-h-[23px] min-w-0 flex-1 text-16"
      rows={1}
      aria-label={t.askAnything}
      placeholder={t.askAnything}
      presentIds={[assistant.id, ...called]}
      inline
      onpick={(agent) => (called = [...new Set([...called, agent.id])].filter((id) => id !== assistant.id))}
      bind:value={app.newRequest}
      bind:element={field}
      onsend={send}
    />
    <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" size={44} />
  </form>
  {#if files.length > 0}
    <ul class="flex flex-wrap gap-2" aria-label={t.attachments}>
      {#each files as file, index (index)}
        <li class="flex h-11 min-w-0 items-center gap-1 rounded-full bg-field pl-4">
          <span class="truncate">{file.name}</span>
          <IconButton icon="x" label={t.takeOut(file.name)} size={44} onclick={() => (files = files.filter((other) => other !== file))} />
        </li>
      {/each}
    </ul>
  {/if}
  {#if suggests}
    <ul class="flex flex-wrap gap-2" aria-label={t.home.suggestions}>
      {#each suggested as name (name)}
        <li>
          <button
            type="button"
            class={['flex h-11 items-center gap-2 rounded-full border border-line px-4 text-14', !narrow.current && 'hover:bg-field']}
            onclick={() => void startWith(t.home[name].start)}
          >
            <span class="flex text-muted"><Icon name={icon[name]} size={16} /></span>{t.home[name].label}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <input
    type="file"
    multiple
    hidden
    bind:this={picker}
    onchange={(event) => {
      add?.(event.currentTarget.files ?? [])
      event.currentTarget.value = ''
    }}
  />
</div>
