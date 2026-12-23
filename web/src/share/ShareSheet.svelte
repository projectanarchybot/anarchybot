<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Modal from '../ui/Modal.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import Select from '../ui/Select.svelte'
  import { more } from '../ui/moreIcons'
  import type { IconSource } from '../ui/icons'
  import { forgetShared, readShared, type Shared } from './shared'

  let { workspace }: { workspace: Workspace } = $props()

  const app = useApp()
  const id = $props.id()

  /** Who reads it and decides: the assistant, or else the first bot there is. */
  const helper = $derived(workspace.agents.find((one) => one.id === app.assistantId) ?? choosable(workspace.agents)[0])
  type Choice = { value: 'decide' | 'task' | 'put'; icon: IconSource; tone: 'violet' | 'green' | 'blue'; name: string; detail: string }
  const choices = $derived.by(() => {
    const offered: Choice[] = []
    if (helper) {
      offered.push(
        { value: 'decide', icon: 'sparkle', tone: 'violet', name: t.share.decides(helper.name), detail: t.share.decidesDetail },
        { value: 'task', icon: 'listChecks', tone: 'green', name: t.share.task, detail: t.share.taskDetail },
      )
    }
    if (workspace.conversations.length > 0) {
      offered.push({ value: 'put', icon: 'messageCircle', tone: 'blue', name: t.share.put, detail: t.share.putDetail })
    }
    return offered
  })

  let shared = $state.raw<Shared>()
  let chosen = $state<'decide' | 'task' | 'put'>('decide')
  let into = $state('')
  let note = $state('')
  void readShared().then((read) => (shared = read))

  const some = $derived(shared !== undefined && (shared.files.length > 0 || shared.text !== ''))

  async function close() {
    await forgetShared()
    location.hash = '#/'
  }

  async function send() {
    if (!shared || !some) return
    const { files, text } = shared
    const request = { decide: t.share.decideRequest, task: t.share.taskRequest, put: note.trim() ? '' : t.share.putRequest }[chosen]
    const written = [request, note.trim(), text].filter(Boolean).join('\n\n')
    await forgetShared()
    if (chosen === 'put') app.sendTo(into || workspace.conversations[0]!.id, written, files)
    else if (helper) app.startConversation([helper.id], { files, written: { text: written } })
  }
</script>

<Modal labelledby={id} onclose={close} width={440} placement="search">
  <header class="flex h-15 flex-none items-center gap-2 px-3">
    <IconButton icon="x" label={t.voice.close} size={44} iconSize={20} onclick={close} />
    <h2 class="text-16 font-semibold" {id}>{t.share.title}</h2>
  </header>
  <form
    class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto px-4 pt-2 pb-6"
    onsubmit={(event) => {
      event.preventDefault()
      void send()
    }}
  >
    {#if shared}
      {#each shared.files as file, at (at)}
        <div class="flex min-h-19 flex-none items-center gap-3 rounded-[22px] bg-field px-3.5">
          <IconTile icon={more.fileText} tone="yellow" size={44} />
          <p class="min-w-0">
            <span class="block truncate font-semibold">{file.name}</span>
            <span class="block text-13 text-muted">{fileSize(file.size)}</span>
          </p>
        </div>
      {/each}
      {#if shared.text}<p class="line-clamp-4 flex-none rounded-[22px] bg-field px-4 py-3 [overflow-wrap:anywhere] whitespace-pre-wrap">{shared.text}</p>{/if}
      {#if !some}<p class="text-center text-muted">{t.share.empty}</p>{/if}
    {/if}
    {#if !helper}<NoBot />{/if}
    <fieldset class="mt-3 flex flex-none flex-col gap-2.5">
      <legend class="sr-only">{t.share.what}</legend>
      {#each choices as choice (choice.value)}
        <label
          class="relative flex min-h-17 cursor-pointer items-center gap-3 rounded-[22px] bg-panel px-3.5 outline-1 -outline-offset-1 outline-line has-checked:outline-2 has-checked:-outline-offset-2 has-checked:outline-blue has-focus-visible:ring-2 has-focus-visible:ring-blue"
        >
          <input type="radio" class="peer absolute inset-0 cursor-pointer appearance-none rounded-[22px]" name="{id}-choice" value={choice.value} bind:group={chosen} />
          <IconTile icon={choice.icon} tone={choice.tone} size={40} />
          <span class="min-w-0 flex-1">
            <span class="block font-semibold">{choice.name}</span>
            <span class="block text-13 text-muted">{choice.detail}</span>
          </span>
          <Icon name="check" size={20} class="invisible text-blue-ink peer-checked:visible" />
        </label>
      {/each}
    </fieldset>
    {#if chosen === 'put'}
      <Select aria-label={t.share.which} value={into || (workspace.conversations[0]?.id ?? '')} onchoose={(value) => (into = value)}>
        {#each workspace.conversations as conversation (conversation.id)}
          <option value={conversation.id}>{conversation.title}</option>
        {/each}
      </Select>
    {/if}
    {#if choices.length > 0}
      <div class="mt-auto flex flex-col gap-2.5 pt-3">
        <input
          class="h-14 rounded-full bg-card px-5 text-16 outline-1 -outline-offset-1 outline-outline focus-visible:outline-2 focus-visible:outline-blue"
          aria-label={t.share.note}
          placeholder={t.share.note}
          bind:value={note}
        />
        <Button type="submit" look="strong" class="h-13 text-15" inert={!some}>{t.send}</Button>
      </div>
    {/if}
  </form>
</Modal>
