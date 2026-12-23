<script lang="ts">
  import { TALKS, type Talk } from '../agents/talk'
  import { useApp, wide } from '../lib/app.svelte'
  import { COLORS, SHAPES } from '../lib/agents'
  import { nameProblem, type NameProblem } from '../lib/page-agents'
  import { Asking } from '../lib/asking.svelte'
  import type { AgentColor, AgentShape, FirstBot } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import EngineList from '../engines/EngineList.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Logo from '../ui/Logo.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import HelpersStep from './HelpersStep.svelte'
  import MainStep from './MainStep.svelte'
  import type { Helpers, Main } from './choices'

  const app = useApp()
  const loading = new Asking()
  const known = app.settings ? undefined : loading.run(() => app.change({ type: 'settings' }))

  let step = $state(1)
  let main = $state<Main>({ name: t.firstUse.mainName, shape: SHAPES[0]!, color: COLORS[0]!, talk: 'warm', callsMe: '' })
  let helpers = $state<Helpers>({ chosen: [], own: undefined })
  let ready = $state.raw<FirstBot[]>([])
  let nameError = $state<NameProblem>()
  const connected = $derived(app.settings?.engines.some((engine) => engine.account) === true)

  app.ask({ type: 'readyBots' }).then(
    (bots) => (ready = bots.filter((bot) => !bot.later)),
    () => {},
  )

  function toHelpers() {
    nameError = nameProblem(main.name.trim(), [], '')
    if (!nameError) step = 2
  }

  /** With an account already there is nothing left to ask, even when that is only known later. */
  async function afterHelpers() {
    if (!connected) step = 3
    const here = step
    await known
    if (connected && step === here) void finish()
  }

  const asking = new Asking()

  async function finish() {
    // Read now: this screen leaves as soon as the assistant exists.
    const { name, shape, color, talk, callsMe } = $state.snapshot(main)
    const { chosen, own } = $state.snapshot(helpers)
    const offered = ready.filter((bot) => chosen.includes(bot.key))
    const words = t.firstUse
    const suggestion = offered[0] ? words.bots[offered[0].key].first : words.first
    const persona = { callsMe: callsMe.trim(), ...TALKS[talk as Talk], remember: '', subjects: [] }
    const greeting = words.greeting(name.trim(), persona.callsMe)
    await asking.run(async () => {
      await app.ask({ type: 'startAssistant', agentId: newId(), conversationId: newId(), messageId: newId(), name: name.trim(), shape, color, persona, greeting })
      for (const bot of offered) {
        const { name, job, instructions } = words.bots[bot.key]
        await app.ask({ type: 'addBot', agentId: newId(), ready: bot.key, name, role: job, instructions, shape: bot.shape, color: bot.color })
      }
      if (own?.name.trim()) {
        const look = { shape: SHAPES.at(-1) as AgentShape, color: COLORS.at(-1) as AgentColor }
        await app.ask({ type: 'addBot', agentId: newId(), name: own.name.trim(), role: own.does.trim(), instructions: own.does.trim(), ...look })
      }
      app.newRequest = suggestion
      location.hash = '#/'
    })
  }
</script>

<main class="flex h-full w-full gap-3 overflow-y-auto mid:p-3">
  <div class="flex min-h-full w-full flex-col gap-6 px-16 py-11 max-mid:px-4 max-mid:py-4 mid:rounded-[24px] mid:surface wide:w-225 wide:flex-none">
    <div class="flex items-center gap-2.5">
      <Logo /><span class="flex-1 text-18 font-semibold">anarchy</span>
      <span class="text-13 text-muted tabular-nums">{t.firstUse.step(step)}</span>
    </div>
    <div class="flex gap-1.5" aria-hidden="true">
      {#each [1, 2, 3] as number (number)}<span class={['h-1.5 flex-1 rounded-full', number <= step ? 'bg-ink' : 'bg-line']}></span>{/each}
    </div>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if step === 1}
      <MainStep bind:main {nameError} onnext={toHelpers} />
    {:else if step === 2}
      <HelpersStep main={main.name} {ready} bind:helpers onback={() => (step = 1)} onnext={afterHelpers} />
    {:else}
      <h1 class="text-34 font-semibold text-balance max-mid:text-28">{t.firstUse.accountTitle}</h1>
      <p class="text-16 text-muted">{t.firstUse.accountNote}</p>
      {#if loading.failure}<Alert>{loading.failure}</Alert>{/if}
      {#if app.settings}
        <EngineList settings={app.settings} />
      {:else if loading.busy}
        <Spinner label={t.settingsPage.loading} />
      {/if}
      <div class="mt-auto flex gap-2">
        <Button class="h-12 px-5" onclick={() => (step = 2)}>{t.back}</Button>
        <span class="flex-1"></span>
        <Button look="strong" class="h-12 px-6" disabled={!connected} aria-busy={asking.busy} onclick={() => void finish()}>{t.firstUse.start}</Button>
      </div>
    {/if}
  </div>
  <!-- What the bots would say, so that the choice is seen at once. -->
  {#if wide.current}
    <div class="flex flex-1 flex-col justify-center gap-4 px-10" aria-hidden="true">
      {#each [{ ...main, line: t.firstUse.says(helpers.chosen.length > 0), state: 'listening' as const }, ...ready.filter((bot) => helpers.chosen.includes(bot.key)).map((bot) => ({ ...bot, line: t.firstUse.bots[bot.key].says, state: 'done' as const }))] as one, index (index)}
        <div class="flex items-end gap-3">
          <Bot agent={one} size={48} state={one.state} />
          <p class="w-80 rounded-[22px] rounded-bl-lg surface px-4.5 py-3 text-16">{one.line}</p>
        </div>
      {/each}
    </div>
  {/if}
</main>
