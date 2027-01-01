<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../../lib/app.svelte'
  import { latest } from '../../lib/latest.svelte'
  import { t } from '../../lib/page-texts'
  import type { Profile } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Bot from '../../ui/Bot.svelte'
  import Button from '../../ui/Button.svelte'

  /** The new bot asks what it needs, one question at a time, and `onstart` fills its page with what was said. */
  type Props = { bot: Profile; job: string; onstart: (instructions: string) => void }
  let { bot, job: known, onstart }: Props = $props()

  const app = useApp()

  let job = $state(untrack(() => known))
  let written = $state('')
  let field = $state<HTMLInputElement>()
  /** One for each question already passed, empty when it was skipped. */
  let answers = $state.raw<string[]>([])

  const asked = latest(() => {
    const about = job
    if (!about) return
    return () => app.ask({ type: 'askToPrepare', engine: bot.engine, model: bot.model, name: bot.name.trim(), job: about })
  })
  const questions = $derived(asked.value)
  const current = $derived(questions?.[answers.length])
  const name = $derived(bot.name.trim())

  function pass(answer: string) {
    answers = [...answers, answer.trim()]
    written = ''
    // The answer picked goes away: the keyboard stays where the next one is written.
    field?.focus()
  }

  function send() {
    if (written.trim() === '') return
    if (job) pass(written)
    else {
      job = written.trim()
      written = ''
    }
  }

  function start() {
    const told = (questions ?? []).flatMap(({ question }, at) => (answers[at] ? [`${question} ${answers[at]}`] : []))
    onstart([job, ...told].join('\n'))
  }
</script>

{#snippet said(text: string)}
  <p class="max-w-[85%] self-end rounded-[18px] bg-strong px-4 py-2.5 text-on-strong [overflow-wrap:anywhere]">{text}</p>
{/snippet}

<section class="mx-auto flex w-full max-w-140 flex-col gap-3.5 rounded-[28px] bg-field p-6 max-mid:p-4" aria-label={t.prepared.ask}>
  <div class="flex items-center gap-3">
    <Bot agent={bot} size={44} state="listening" />
    <span class="min-w-0 flex-1 truncate font-semibold">{name || t.form.newAgent}</span>
  </div>
  <div class="flex flex-col gap-3.5" aria-live="polite">
    {#if job}
      {@render said(job)}
      {#each (questions ?? []).slice(0, answers.length) as { question }, at (at)}
        <p class="text-muted">{question}</p>
        {#if answers[at]}{@render said(answers[at])}{/if}
      {/each}
    {/if}
    {#if !job}
      <p class="text-16 font-medium">{t.prepared.job(name)}</p>
    {:else if asked.failure}
      <Alert>{asked.failure}</Alert>
    {:else if !questions}
      <p class="text-muted">{t.prepared.thinking}</p>
    {:else if current}
      <p class="text-16 font-medium">{current.question}</p>
    {/if}
  </div>
  {#if !job || current}
    {#if current && current.options.length > 0}
      <div class="flex flex-wrap gap-2">
        {#each current.options as option (option)}
          <Button class="h-11 px-4" onclick={() => pass(option)}>{option}</Button>
        {/each}
      </div>
    {/if}
    <form
      class="flex flex-wrap gap-2"
      onsubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      <input
        class="control h-11 min-w-40 flex-1 max-mid:text-16"
        aria-label={current ? current.question : t.prepared.job(name)}
        placeholder={job ? t.prepared.answer : t.prepared.jobHint}
        maxlength={1000}
        bind:value={written}
        bind:this={field}
      />
      <Button look="strong" class="h-11 px-4.5" type="submit">{t.prepared.send}</Button>
      {#if current}<Button look="quiet" class="h-11 px-3" onclick={() => pass('')}>{t.prepared.skip}</Button>{/if}
    </form>
  {/if}
  {#if job && (answers.length > 0 || (questions && !current) || asked.failure)}
    <div class="flex items-center gap-3 rounded-[18px] px-3.5 py-3 surface">
      <p class="min-w-0 flex-1">
        <span class="block font-semibold">{t.prepared.ready}</span>
        <span class="block text-13 text-muted">{t.prepared.rest(name)}</span>
      </p>
      <Button look="strong" class="h-11 px-4.5" onclick={start}>{t.prepared.start}</Button>
    </div>
  {/if}
</section>
