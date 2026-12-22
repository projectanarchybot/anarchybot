<script lang="ts">
  import { untrack } from 'svelte'
  import EngineList from '../../engines/EngineList.svelte'
  import { nameProblem, type NameProblem } from '../../lib/agents'
  import { narrow, useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import type { Manner, Persona } from '../../lib/protocol'
  import { t } from '../../lib/page-texts'
  import Alert from '../../ui/Alert.svelte'
  import Bubbles from '../../ui/Bubbles.svelte'
  import Button from '../../ui/Button.svelte'
  import Field from '../../ui/Field.svelte'
  import IconButton from '../../ui/IconButton.svelte'
  import Logo from '../../ui/Logo.svelte'
  import Segmented from '../../ui/Segmented.svelte'
  import FigurePicker from '../FigurePicker.svelte'
  import { draftKept, forgetDraft, keepDraft, type Draft } from './draft'
  import SubjectTiles from './SubjectTiles.svelte'

  const app = useApp()
  const finishing = new Asking()

  let draft = $state<Draft>(draftKept())
  let nameError = $state<NameProblem>()
  let heading = $state<HTMLElement>()
  $effect(() => keepDraft($state.snapshot(draft)))

  const connected = $derived(app.settings?.engines.some((engine) => engine.account) === true)
  /** With an account already there, the last step is not shown. */
  const steps = $derived(connected && draft.step < 3 ? 2 : 3)
  const name = $derived(draft.name.trim())
  const shown = $derived(name || t.persona.name)
  const manners = (['direct', 'close', 'formal'] as const).map((value: Manner) => ({ value, label: t.persona.manners[value] }))

  const lines = $derived.by(() => {
    const greeting = { text: t.welcome.greetings[draft.manner](draft.callsMe.trim(), shown) }
    if (draft.step === 1) return [greeting, { mine: true, text: t.welcome.sample }, { text: t.welcome.samples[draft.manner] }]
    if (draft.step === 3) return [{ text: t.welcome.soon }]
    const promises = draft.subjects.slice(0, 3).map((subject) => ({ text: t.welcome.promises[subject] }))
    return promises.length > 0 ? promises : [greeting]
  })

  /** The new question is read out, and the keys go on from it. */
  function to(step: Draft['step']) {
    draft.step = step
    queueMicrotask(() => heading?.focus())
  }

  function next() {
    if (draft.step === 1) {
      nameError = nameProblem(name, [], '')
      if (!nameError) to(2)
    } else if (draft.step === 2 && !connected) to(3)
    else void finish()
  }

  // Signing in is what the last step is for: once done, there is nothing else to press.
  $effect(() => {
    if (draft.step === 3 && connected) untrack(() => void finish())
  })

  async function finish() {
    if (finishing.busy) return
    const { manner, subjects, shape, color, ids } = $state.snapshot(draft)
    const persona: Persona = { callsMe: draft.callsMe.trim(), manner, length: 'medium', remember: '', subjects }
    const greeting = t.welcome.greetings[manner](persona.callsMe, name)
    const done = await finishing.run(async () => {
      await app.ask({ type: 'startAssistant', agentId: ids.agent, conversationId: ids.conversation, messageId: ids.message, name, shape, color, persona, greeting })
      if (!subjects.includes('agenda')) return
      await app.ask({
        type: 'putRoutine',
        routine: {
          id: ids.routine,
          ...t.welcome.morning,
          agentId: ids.agent,
          on: true,
          when: { kind: 'clock', days: [0, 1, 2, 3, 4, 5, 6], at: '08:00' },
          zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
          where: 'same',
        },
      })
    })
    if (done) forgetDraft()
  }
</script>

{#snippet footer()}
  <div class="flex flex-none items-center gap-3">
    {#if draft.step > 1 && !narrow.current}
      <Button look="quiet" class="h-13 px-4 text-16" onclick={() => to(draft.step === 3 ? 2 : 1)}>{t.welcome.back}</Button>
    {/if}
    <span class="flex-1 max-mid:hidden"></span>
    {#if draft.step === 2}
      <Button class="h-13 px-6 text-16 max-mid:flex-1" onclick={() => ((draft.subjects = []), next())}>{t.welcome.skip}</Button>
    {/if}
    {#if draft.step < 3}
      <Button look="strong" type="submit" class="h-13 px-7 text-16 max-mid:flex-1" inert={finishing.busy}>
        {draft.step === 2 && connected ? t.welcome.finish : t.welcome.next}
      </Button>
    {/if}
  </div>
{/snippet}

<div class="flex h-full w-full gap-3 mid:p-3">
  <form
    class="flex min-h-0 min-w-0 flex-1 flex-col gap-7 overflow-y-auto px-22 py-12 mid:max-w-190 mid:rounded-[24px] mid:surface max-mid:gap-5 max-mid:px-5 max-mid:pt-3 max-mid:pb-7"
    novalidate
    onsubmit={(event) => {
      event.preventDefault()
      next()
    }}
  >
    <header class="flex flex-none flex-col gap-4">
      <div class="flex min-h-11 items-center gap-2.5">
        {#if narrow.current && draft.step > 1}
          <IconButton icon="chevronLeft" label={t.welcome.back} size={44} iconSize={22} onclick={() => to(draft.step === 3 ? 2 : 1)} />
        {/if}
        <Logo />
        <span class="flex-1 text-16 font-semibold">anarchy</span>
        <span class="text-14 text-muted" role="status">{t.welcome.step(draft.step, steps)}</span>
      </div>
      <div class="flex gap-1.5" aria-hidden="true">
        {#each { length: steps }, index (index)}
          <span class={['h-1.5 flex-1 rounded-full', index < draft.step ? 'bg-strong' : 'bg-line']}></span>
        {/each}
      </div>
    </header>

    <div class="flex flex-1 flex-col justify-center gap-7 max-mid:justify-start max-mid:gap-5">
      <div class="flex flex-col gap-1.5">
        <h1 class="text-34 font-semibold outline-none max-mid:text-28" tabindex="-1" bind:this={heading}>
          {draft.step === 1 ? t.welcome.who : draft.step === 2 ? t.welcome.what(shown) : t.welcome.account(shown)}
        </h1>
        <p class="text-16 text-muted">
          {draft.step === 1 ? t.welcome.whoNote : draft.step === 2 ? t.welcome.whatNote : t.welcome.accountNote}
        </p>
      </div>

      {#if finishing.failure}<Alert>{finishing.failure}</Alert>{/if}
      {#if draft.step === 1}
        <div class="flex flex-col gap-5.5">
          <Field label={t.persona.name} error={nameError && t.persona.nameProblem[nameError]}>
            {#snippet children(field)}
              <input class="control h-13 text-16" autocomplete="off" maxlength="40" {...field} bind:value={draft.name} oninput={() => (nameError = undefined)} />
            {/snippet}
          </Field>
          <FigurePicker bind:shape={draft.shape} bind:color={draft.color} />
          <div class="flex flex-col gap-2">
            <span class="font-medium" aria-hidden="true">{t.persona.manner}</span>
            <Segmented label={t.persona.manner} options={manners} fill bind:value={draft.manner} />
          </div>
          <Field label={t.persona.callsMe}>
            {#snippet children(field)}
              <input class="control h-13 text-16" autocomplete="given-name" maxlength="40" {...field} bind:value={draft.callsMe} />
            {/snippet}
          </Field>
        </div>
      {:else if draft.step === 2}
        <SubjectTiles bind:chosen={draft.subjects} />
      {:else if app.settings}
        <div class="flex flex-col gap-3">
          <EngineList settings={app.settings} plain />
        </div>
      {/if}
    </div>

    {@render footer()}
  </form>

  {#if !narrow.current}
    <aside class="flex min-w-0 flex-1 flex-col justify-center gap-3.5 overflow-y-auto px-14" aria-label={t.welcome.preview}>
      <Bubbles agent={{ shape: draft.shape, color: draft.color }} {lines} />
    </aside>
  {/if}
</div>
