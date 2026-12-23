<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { FilledForm } from '../lib/protocol'
  import { describeWhen } from '../routines/words'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** A sentence that fills the form below, to be seen and changed before anything is on. */
  type Props = { what: 'routine' | 'automation'; onuse: (form: FilledForm) => void }
  let { what, onuse }: Props = $props()

  const app = useApp()
  const writing = new Asking()

  let sentence = $state('')
  let form = $state.raw<FilledForm>()

  /** What was written, as one reads it before using it. */
  const told = $derived.by(() => {
    if (!form) return undefined
    if (form.kind === 'routine') return { agentId: form.agentId, when: describeWhen(form.when), does: form.name }
    const { plan } = form
    const { lead, word } = t.automations.events[plan.event]
    return { agentId: plan.steps[0]?.agentId ?? '', when: [lead, word].filter(Boolean).join(' '), does: plan.name }
  })

  async function write() {
    const said = sentence.trim()
    if (!said) return
    form = undefined
    await writing.run(async () => (form = await app.ask({ type: 'writeFrom', what, sentence: said })))
  }

  /** Inside the form it fills, where Enter would otherwise save that one. */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.isComposing) return
    event.preventDefault()
    void write()
  }
</script>

<section class="flex flex-none flex-col gap-3.5 rounded-3xl surface p-5" aria-label={t.write.title}>
  <input
    class="control h-12 max-mid:text-16"
    autocomplete="off"
    enterkeyhint="go"
    maxlength="500"
    aria-label={t.write.label}
    placeholder={t.write[what]}
    bind:value={sentence}
    {onkeydown}
  />
  {#if writing.busy}<Spinner label={t.write.title} />{/if}
  {#if writing.failure}<Alert>{writing.failure}</Alert>{/if}
  {#if form && told}
    <div class="flex min-h-15 items-center gap-3 rounded-[18px] bg-field px-3.5">
      <Bot agent={app.agent(told.agentId)} size={36} state="done" />
      <div class="min-w-0 flex-1">
        <p class="truncate leading-5 font-semibold">{told.when}</p>
        <p class="line-clamp-2 text-13 text-muted">{told.does}</p>
      </div>
      <Button class="h-11 px-4" onclick={() => onuse(form!)}>{t.write.use}</Button>
    </div>
  {/if}
  <p class="text-13 text-muted">{t.write.before}</p>
</section>
