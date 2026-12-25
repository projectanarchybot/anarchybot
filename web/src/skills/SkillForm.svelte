<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Editing } from '../lib/editing.svelte'
  import type { SkillDraft, SkillFile } from '../lib/protocol'
  import { SKILLS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import EditorForm from '../ui/EditorForm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import MarkdownField from '../ui/MarkdownField.svelte'
  import { fieldsOf, LONGEST_ABOUT, LONGEST_NAME, LONGEST_TEXT, tooLong } from './drafts'
  import IconPicker from './IconPicker.svelte'
  import SkillFiles from './SkillFiles.svelte'
  import AgentToggles from '../ui/AgentToggles.svelte'

  type Props = {
    first: { saved: SkillDraft; draft?: SkillDraft }
    /** The suggestion that saving accepts. */
    answers?: string
    /** The files the skill has as it was opened. */
    files: SkillFile[]
    /** Starts with the text as it reads. */
    open: boolean
    onsaved: (id: string) => void
    oncancel: () => void
  }
  let { first, answers, files, open, onsaved, oncancel }: Props = $props()

  const app = useApp()

  /** Grows with what is sent here and with the files of a version someone else left. */
  // svelte-ignore state_referenced_locally
  let known = $state.raw(files)

  async function theirs(written: SkillDraft) {
    const skill = await app.ask({ type: 'skill', id: written.id })
    known = [...known, ...skill.files]
    return skill
  }

  // svelte-ignore state_referenced_locally
  const editing = new Editing(first, {
    put: (written) => app.ask({ type: 'putSkill', skill: written, answers }),
    get: theirs,
    fields: fieldsOf,
  })

  const long = $derived(tooLong(editing.draft.text))

  async function remove() {
    if (await editing.remove(() => app.ask({ type: 'removeSkill', id: editing.saved.id }))) location.replace(SKILLS)
  }
</script>

<main class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full max-mid:w-full mid:overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-2 px-7 py-5 max-mid:px-4 max-mid:py-3">
    <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={oncancel} />
    <h1 class={['min-w-0 flex-1 truncate font-semibold', narrow.current ? 'text-22' : 'text-28']}>{editing.draft.name || t.skills.add}</h1>
  </header>
  <div class="min-h-0 flex-1 overflow-y-auto px-7 pb-7 max-mid:px-4 max-mid:pb-4">
    <EditorForm
      {editing}
      meanwhile={{ note: t.skills.meanwhile, label: t.skills.meanwhileDifference }}
      blocked={long}
      class="mx-auto max-w-3xl"
      removal={editing.saved.version > 0
        ? { title: t.skills.removeTitle(editing.saved.name), text: t.skills.removeText, confirmLabel: t.form.removeConfirm(editing.saved.name) }
        : undefined}
      onsaved={() => onsaved(editing.saved.id)}
      onremove={() => void remove()}
      {oncancel}
    >
      <label class="flex flex-col gap-2 font-medium">
        {t.skills.name}
        <input class="control h-12 font-normal max-mid:text-16" autocomplete="off" required maxlength={LONGEST_NAME} bind:value={editing.draft.name} />
      </label>
      <label class="flex flex-col gap-2 font-medium">
        {t.skills.about}
        <input class="control h-12 font-normal max-mid:text-16" autocomplete="off" required maxlength={LONGEST_ABOUT} bind:value={editing.draft.about} />
      </label>
      <IconPicker bind:icon={editing.draft.icon} bind:color={editing.draft.color} />
      <MarkdownField label={t.skills.text} placeholder={t.skills.textHint} preview={open} bind:value={editing.draft.text} />
      {#if long}<Alert>{t.skills.tooLong(LONGEST_TEXT / 1000)}</Alert>{/if}
      <SkillFiles bind:ids={() => editing.draft.files ?? [], (ids) => (editing.draft.files = ids)} {known} onsent={(file) => (known = [...known, file])} />
      <AgentToggles label={t.skills.usedBy} bind:agentIds={editing.draft.agentIds} />
    </EditorForm>
  </div>
</main>
