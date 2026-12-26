<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { RoutinePlan, WaitCondition, Workspace } from '../lib/protocol'
  import Icon from '../ui/Icon.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { byChange, WATCHED } from './rules'

  type Props = { workspace: Workspace; draft: RoutinePlan }
  let { workspace, draft = $bindable() }: Props = $props()

  const app = useApp()
  /** What a day is first asked for is this far ahead. */
  const AHEAD = 30 * 86_400_000
  const MOSTS = [1, 2, 3, 5, 10, 20, 50]

  const watched = $derived(draft.check && WATCHED[draft.check.when])
  const tasks = latest(() => (watched === 'task' ? () => app.ask({ type: 'items', kind: 'task', done: false }) : undefined))
  const titles = $derived([...new Set(workspace.conversations.map((one) => one.title))])
  /** What is chosen and can no longer be listed: it stays chosen. */
  const gone = $derived.by(() => {
    const of = draft.check?.of
    if (!of) return undefined
    if (watched === 'task') return tasks.value && !tasks.value.some((one) => one.id === of) ? { value: of, name: t.routinesPage.otherTask } : undefined
    return titles.includes(of) ? undefined : { value: of, name: of }
  })
  const choices = $derived(
    watched === 'task'
      ? { empty: t.routinesPage.chooseTask, list: (tasks.value ?? []).map((one) => ({ value: one.id, name: one.title })) }
      : { empty: t.routinesPage.chooseConversation, list: titles.map((title) => ({ value: title, name: title })) },
  )

  function watch(chosen: string) {
    if (chosen === '') {
      draft.check = undefined
      return
    }
    const when = chosen as WaitCondition
    // The same thing watched another way keeps what was said of it.
    const of = draft.check && WATCHED[draft.check.when] === WATCHED[when] ? draft.check.of : ''
    draft.check = { when, of }
  }
</script>

<!-- A flow always tells how it ended, and a watch only what changed. -->
{#if draft.flowId === undefined && !draft.watch}
  <SwitchLine
    name={t.routinesPage.onlyNews}
    help={t.routinesPage.onlyNewsHelp}
    largerHelp
    get={() => draft.onlyNews === true}
    set={(on) => {
      draft.onlyNews = on || undefined
      // What is remembered is only for telling what changed.
      if (!on) draft.remember = undefined
    }}
  />
  {#if draft.onlyNews}
    <SwitchLine
      name={t.routinesPage.remember}
      help={t.routinesPage.rememberHelp}
      largerHelp
      get={() => draft.remember === true}
      set={(on) => (draft.remember = on || undefined)}
    />
  {/if}
  {#if workspace.calls}
    <SwitchLine
      name={t.routinesPage.ringMe}
      help={t.routinesPage.ringMeHelp}
      largerHelp
      get={() => draft.ring === true}
      set={(on) => (draft.ring = on || undefined)}
    />
  {/if}
{/if}

{#if !draft.watch}
  <div class="flex flex-col gap-2">
    <span class="font-medium" aria-hidden="true">{t.routinesPage.check}</span>
    <Select class="w-full" aria-label={t.routinesPage.check} value={draft.check?.when ?? ''} onchoose={watch}>
      <option value="">{t.routinesPage.noCheck}</option>
      {#each Object.entries(t.routinesPage.checks) as [when, name] (when)}
        <option value={when}>{name}</option>
      {/each}
    </Select>
    {#if draft.check && watched}
      {#if watched === 'task' || watched === 'conversation'}
        <Select
          class="w-full"
          aria-label={t.routinesPage.checkOf[watched]}
          required
          value={draft.check.of}
          onchoose={(of) => (draft.check = { when: draft.check!.when, of })}
        >
          <option value="" disabled>{choices.empty}</option>
          {#if gone}<option value={gone.value}>{gone.name}</option>{/if}
          {#each choices.list as one (one.value)}
            <option value={one.value}>{one.name}</option>
          {/each}
        </Select>
      {:else}
        <span class="relative flex">
          {#if watched === 'page'}<Icon name="globe" class="pointer-events-none absolute top-3.75 left-4 text-muted" />{/if}
          <input
            class={['control h-12 max-mid:text-16', watched === 'page' && 'pl-11.5']}
            aria-label={t.routinesPage.checkOf[watched]}
            placeholder={watched === 'page' ? t.routinesPage.pagePlaceholder : t.routinesPage.filePlaceholder}
            autocomplete="off"
            spellcheck="false"
            required
            bind:value={draft.check.of}
          />
        </span>
      {/if}
      <p class="text-13 text-muted">{t.routinesPage.checkHelp(byChange(draft.check.when))}</p>
    {/if}
  </div>
{/if}

<!-- A time of the clock or an interval can be lost; a call that arrives cannot. -->
{#if draft.when.kind !== 'call'}
  <label class="flex flex-col gap-2 font-medium">
    {t.routinesPage.missed}
    <Select class="font-normal" value={draft.missed ?? ''} onchoose={(missed) => (draft.missed = (missed || undefined) as RoutinePlan['missed'])}>
      <option value="">{t.routinesPage.missedWhen.default}</option>
      {#each ['always', 'recent', 'skip'] as const as choice (choice)}
        <option value={choice}>{t.routinesPage.missedWhen[choice]}</option>
      {/each}
    </Select>
  </label>
{/if}
<!-- One of the clock runs once a day already. -->
{#if draft.when.kind !== 'clock' || draft.perDay !== undefined}
  <label class="flex flex-col gap-2 font-medium">
    {t.routinesPage.perDay}
    <Select class="font-normal" value={String(draft.perDay ?? '')} onchoose={(most) => (draft.perDay = most === '' ? undefined : Number(most))}>
      <option value="">{t.routinesPage.noMost}</option>
      {#each [...new Set([...MOSTS, ...(draft.perDay === undefined ? [] : [draft.perDay])])].sort((a, b) => a - b) as most (most)}
        <option value={String(most)}>{t.routinesPage.times(most)}</option>
      {/each}
    </Select>
  </label>
{/if}

<div class="flex flex-col gap-2">
  <span class="font-medium" aria-hidden="true">{t.routinesPage.until}</span>
  <div class="flex gap-2">
    <Select
      class="flex-1"
      aria-label={t.routinesPage.until}
      value={draft.until === undefined ? 'forever' : 'day'}
      onchoose={(chosen) => (draft.until = chosen === 'day' ? dateOf(Date.now() + AHEAD) : undefined)}
    >
      <option value="forever">{t.routinesPage.forever}</option>
      <option value="day">{t.routinesPage.untilDay}</option>
    </Select>
    {#if draft.until !== undefined}
      <input type="date" class="control h-12 w-37.5! flex-none max-mid:text-16" aria-label={t.routinesPage.lastRunDay} required bind:value={draft.until} />
    {/if}
  </div>
  {#if draft.until !== undefined}<p class="text-13 text-muted">{t.routinesPage.untilHelp}</p>{/if}
</div>
