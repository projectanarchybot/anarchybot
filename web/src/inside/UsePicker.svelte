<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { Offered, Picked } from '../lib/protocol'
  import { SKILL_ICONS } from '../skills/drafts'
  import Button from '../ui/Button.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Modal from '../ui/Modal.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import { sameUse, useName } from './uses'

  /**
   * The skills and apps the bots here may be asked to use in the message being written, or with `others` the other
   * conversations that go as context of it.
   */
  let { conversation, others = false, onclose }: { conversation: ConversationView; others?: boolean; onclose: () => void } = $props()

  const app = useApp()
  const titleId = $props.id()

  let offered = $state.raw<Offered>()
  let words = $state('')
  // Opened on what was picked before, and changed here until it is applied.
  // svelte-ignore state_referenced_locally
  let picked = $state.raw<Picked[]>(conversation.using)

  function load() {
    app.ask({ type: 'offered', agentIds: conversation.agentIds }).then(
      (told) => (offered = told),
      () => (offered = { skills: [], apps: [] }),
    )
  }
  if (!untrack(() => others)) load()

  const APPS = {
    calendar: { icon: 'calendar', tone: 'red', about: t.inside.calendarNote },
    mail: { icon: 'mail', tone: 'blue', about: t.inside.mailNote },
  } as const
  const found = (name: string) => name.toLowerCase().includes(words.trim().toLowerCase())
  const conversations = $derived(
    (app.workspace?.conversations ?? [])
      .filter((one) => one.id !== conversation.id && one.title !== '')
      .map(({ id, title }) => ({ use: { kind: 'conversation', id, name: title } satisfies Picked, about: t.inside.conversationNote, icon: 'messageCircle' as const, tone: 'blue' as const })),
  )
  const groups = $derived(
    (others ? [{ title: t.inside.conversations, rows: conversations }] : [
      {
        title: t.inside.skills,
        rows: (offered?.skills ?? []).map(({ id, name, about, icon, color }) => ({ use: { kind: 'skill', id, name } satisfies Picked, about, icon: SKILL_ICONS[icon], tone: color })),
      },
      {
        title: t.inside.apps,
        rows: (offered?.apps ?? []).map((use) => ({ use, ...(APPS[use.id as keyof typeof APPS] ?? { icon: 'plug' as const, tone: 'violet' as const, about: t.inside.appNote }) })),
      },
    ])
      .map((group) => ({ ...group, rows: group.rows.filter((row) => found(useName(row.use))) }))
      .filter((group) => group.rows.length > 0),
  )

  function toggle(use: Picked) {
    picked = picked.some((one) => sameUse(one, use)) ? picked.filter((one) => !sameUse(one, use)) : [...picked, use]
  }

  function apply() {
    conversation.using = picked
    onclose()
  }
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <h2 class="sr-only" id={titleId}>{others ? t.inside.other : t.inside.use}</h2>
  <div class="flex min-h-0 flex-col gap-1 p-3.5">
    <SearchField label={t.inside.search} class="h-12" bind:value={words} />
    <div class="min-h-0 overflow-y-auto">
      {#each groups as group (group.title)}
        <h3 class="px-3.5 pt-3 pb-1.5 text-13 font-medium text-muted">{group.title}</h3>
        <ul class="flex flex-col gap-0.5">
          {#each group.rows as row (row.use.id)}
            {const on = $derived(picked.some((one) => sameUse(one, row.use)))}
            <li>
              <button type="button" class={['flex min-h-15.5 w-full items-center gap-3.5 rounded-2xl px-3 text-left hover:bg-field', on && 'bg-field']} aria-pressed={on} onclick={() => toggle(row.use)}>
                <IconTile icon={row.icon} tone={row.tone} size={32} />
                <span class="flex min-w-0 flex-1 flex-col">
                  <span class="truncate text-16 font-medium">{useName(row.use)}</span>
                  <span class="truncate text-13 text-muted">{row.about}</span>
                </span>
                {#if on}<Icon name="check" class="text-blue-ink" />{/if}
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="px-3.5 py-6 text-center text-muted">
          {#if others || offered}{words.trim() !== '' ? t.inside.noneFound : others ? t.inside.noOtherConversation : t.inside.noneToUse}{/if}
        </p>
      {/each}
    </div>
    <div class="flex items-center gap-2 pt-2.5">
      <Button look="quiet" class="h-12 px-4" onclick={onclose}>{t.cancel}</Button>
      <Button look="strong" class="h-12 flex-1 text-15" onclick={apply}>{t.inside.useThis}</Button>
    </div>
  </div>
</Modal>
