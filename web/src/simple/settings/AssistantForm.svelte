<script lang="ts">
  import { untrack } from 'svelte'
  import { nameProblem, type NameProblem } from '../../lib/agents'
  import { useApp, wide } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import type { Agent, AnswerLength, Manner, Persona } from '../../lib/protocol'
  import { t } from '../../lib/page-texts'
  import Alert from '../../ui/Alert.svelte'
  import Bubbles from '../../ui/Bubbles.svelte'
  import Field from '../../ui/Field.svelte'
  import Segmented from '../../ui/Segmented.svelte'
  import FigurePicker from '../FigurePicker.svelte'

  /** Each change is kept as soon as it is made: there is nothing to press. */
  let { assistant }: { assistant: Agent } = $props()

  const app = useApp()
  const saving = new Asking()

  let persona = $state<Persona>()
  let name = $state(untrack(() => assistant.name))
  let shape = $state(untrack(() => assistant.shape))
  let color = $state(untrack(() => assistant.color))
  let nameError = $state<NameProblem>()
  let saved = $state(false)

  void saving.run(async () => (persona = await app.ask({ type: 'persona' })))

  const manners = (['direct', 'close', 'formal'] as const).map((value: Manner) => ({ value, label: t.persona.manners[value] }))
  const lengths = (['short', 'medium', 'complete'] as const).map((value: AnswerLength) => ({ value, label: t.persona.lengths[value] }))

  async function keep(change: () => Promise<unknown>) {
    saved = false
    saved = await saving.run(change)
  }

  const keepPersona = () => persona && void keep(() => app.ask({ type: 'setPersona', persona: $state.snapshot(persona!) }))

  /** The name and the figure are of the agent, whose other choices are left as they are. */
  function keepLook() {
    nameError = nameProblem(name.trim(), app.workspace?.agents ?? [], assistant.id)
    if (nameError) return
    const agentId = assistant.id
    void keep(async () => {
      const profile = await app.ask({ type: 'profile', agentId })
      await app.ask({ type: 'updateAgent', agentId, profile: { ...profile, name: name.trim(), shape, color } })
    })
  }

  // The figure is chosen with a press, which tells no change of its own.
  $effect(() => {
    if (shape !== untrack(() => assistant.shape) || color !== untrack(() => assistant.color)) untrack(keepLook)
  })
</script>

<div class="flex min-w-0 flex-1 gap-9">
  <div class="flex min-w-0 flex-1 flex-col gap-6">
    {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
    {#if persona}
      <div class="flex flex-wrap gap-4">
        <div class="min-w-48 flex-1">
          <Field label={t.persona.name} error={nameError && t.persona.nameProblem[nameError]}>
            {#snippet children(field)}
              <input class="control h-13 text-16" autocomplete="off" maxlength="40" {...field} bind:value={name} onchange={keepLook} />
            {/snippet}
          </Field>
        </div>
        <div class="min-w-48 flex-1">
          <Field label={t.persona.callsMe}>
            {#snippet children(field)}
              <input class="control h-13 text-16" autocomplete="given-name" maxlength="40" {...field} bind:value={persona!.callsMe} onchange={keepPersona} />
            {/snippet}
          </Field>
        </div>
      </div>
      <FigurePicker bind:shape bind:color size={48} />
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{t.persona.manner}</span>
        <Segmented label={t.persona.manner} options={manners} fill bind:value={() => persona!.manner, (manner) => ((persona!.manner = manner), keepPersona())} />
      </div>
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{t.persona.length}</span>
        <Segmented label={t.persona.length} options={lengths} fill bind:value={() => persona!.length, (length) => ((persona!.length = length), keepPersona())} />
      </div>
      <Field label={t.persona.remember}>
        {#snippet children(field)}
          <textarea class="control min-h-21 resize-y py-3 text-16" maxlength="4000" placeholder={t.persona.rememberPlaceholder} {...field} bind:value={persona!.remember} onchange={keepPersona}
          ></textarea>
        {/snippet}
      </Field>
    {/if}
    <p class="text-14 text-muted" role="status">{saved ? t.plain.saved : ''}</p>
  </div>
  {#if wide.current && persona}
    <aside class="flex w-85 flex-none flex-col justify-center rounded-[24px] bg-window p-5" aria-label={t.welcome.preview}>
      <Bubbles agent={{ shape, color }} lines={[{ mine: true, text: t.plain.sample }, { text: t.plain.samples[persona.manner] }]} />
    </aside>
  {/if}
</div>
