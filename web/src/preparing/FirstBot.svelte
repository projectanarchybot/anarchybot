<script lang="ts">
  import LookPicker from '../agents/LookPicker.svelte'
  import ReadyBots, { type PickedBot } from '../agents/ReadyBots.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { nameProblem, roleOf, type NameProblem } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import type { AgentColor, AgentShape, Workspace } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import Frame from './Frame.svelte'

  /** `back` goes to the first question, while the server is being prepared. */
  type Props = { workspace: Workspace; back?: () => void }
  let { workspace, back }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.preparing.bot)

  // Nothing is filled in nor chosen for the person.
  let name = $state('')
  let does = $state('')
  let shape = $state<AgentShape>()
  let color = $state<AgentColor>()
  let model = $state.raw<PickedBot>()
  let nameError = $state<NameProblem>()
  let open = $state<'models' | 'face'>()

  const complete = $derived(name.trim() !== '' && shape !== undefined && color !== undefined)

  function pick(bot: PickedBot) {
    model = bot
    name = bot.name
    does = bot.instructions
    shape = bot.shape
    color = bot.color
    open = undefined
  }

  function later() {
    void asking.run(() => app.ask({ type: 'botLater' }))
  }

  async function create() {
    if (shape === undefined || color === undefined || name.trim() === '') return
    const called = name.trim()
    nameError = nameProblem(called, workspace.agents, '')
    if (nameError) return
    const said = does.trim()
    // One taken from a model, and left as it was, has the short name of its job.
    const role = model && said === model.instructions ? model.job : roleOf(said)
    const bot = { name: called, role, instructions: said, shape, color, ...(model && { ready: model.key }) }
    const made = await asking.run(() =>
      app.ask({ type: 'startAssistant', agentId: newId(), conversationId: newId(), messageId: newId(), ...bot, greeting: words.greeting(called) }),
    )
    if (made) location.hash = '#/'
  }
</script>

{#snippet face(size: number)}
  {#if shape}
    <span class="flex text-outline"><Bot agent={{ shape, color: color ?? 'blue' }} {size} bare={color === undefined} state={color && 'listening'} /></span>
  {:else}
    <span class="flex items-center justify-center border-[1.5px] border-outline bg-field" style:width="{size}px" style:height="{size}px" style:border-radius="{size * 0.34}px">
      <span class="rounded-full bg-line" style:width="{size * 0.58}px" style:height="{size * 0.26}px"></span>
    </span>
  {/if}
{/snippet}

<Frame
  where={words.header}
  title={words.title}
  note={words.note}
  failure={asking.failure}
  {back}
  next={{ label: words.create, disabled: !complete, busy: asking.busy, run: () => void create() }}
  stacked
  typing
>
  <form
    class="flex flex-col gap-6 max-mid:gap-4"
    novalidate
    onsubmit={(event) => {
      event.preventDefault()
      void create()
    }}
  >
    {#if narrow.current}<div class="flex justify-center" aria-hidden="true">{@render face(104)}</div>{/if}
    <Field label={t.form.name} error={nameError && t.form.nameProblem[nameError]}>
      {#snippet children(field)}
        <input
          class="control h-13 text-16"
          autocomplete="off"
          placeholder={words.namePlaceholder}
          {...field}
          bind:value={name}
          oninput={() => (nameError = undefined)}
          {@attach (input) => input.focus()}
        />
      {/snippet}
    </Field>
    <Field label={words.does}>
      {#snippet children(field)}
        <textarea class="control h-27 resize-none py-3.5 text-16 max-mid:h-24" placeholder={narrow.current ? words.doesShort : words.doesPlaceholder} {...field} bind:value={does}></textarea>
      {/snippet}
    </Field>
    {#if narrow.current}
      <Button class="h-12 w-full" onclick={() => (open = 'face')}>{words.chooseFace}</Button>
    {:else}
      <div class="flex flex-col gap-2">
        <span class="font-medium" aria-hidden="true">{words.face}</span>
        <LookPicker bind:shape bind:color inline />
      </div>
    {/if}
  </form>
  {#snippet extra()}
    <Button look="quiet" class="h-12 px-4" onclick={() => (open = 'models')}>{words.models}</Button>
  {/snippet}
  {#snippet end()}
    <Button look="quiet" class="h-12 px-4" onclick={later}>{t.preparing.later}</Button>
  {/snippet}
  {#snippet aside()}
    <div class="flex flex-col items-center gap-5 px-10 text-center text-muted">
      {@render face(148)}
      <span class="flex flex-col gap-1">
        <span class={['text-20 font-semibold wrap-anywhere', name.trim() !== '' && 'text-ink']}>{name.trim() || words.noName}</span>
        <span class="text-14">{words.appears}</span>
      </span>
    </div>
  {/snippet}
</Frame>

{#if open === 'models'}
  <TitledModal title={words.models} onclose={() => (open = undefined)}>
    <div class="min-h-0 overflow-y-auto"><ReadyBots {workspace} onpick={pick} /></div>
  </TitledModal>
{:else if open === 'face'}
  <Dialog title={words.face} submitLabel={words.faceDone} onclose={() => (open = undefined)} onsubmit={() => (open = undefined)}>
    <LookPicker bind:shape bind:color />
  </Dialog>
{/if}
