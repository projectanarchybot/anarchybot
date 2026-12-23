<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Agent, LearnedSkill } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Spinner from '../ui/Spinner.svelte'

  /** What a bot would learn from an answer, changed by the person before it is kept. */
  type Props = { agent: Agent; conversationId: string; messageId: string; onclose: () => void }
  let { agent, conversationId, messageId, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let proposal = $state.raw<LearnedSkill>()
  let name = $state('')
  /** The steps as the person writes them, one to a line. */
  let text = $state('')
  let changing = $state(false)

  const steps = $derived(text.split('\n').map((line) => line.trim()).filter((line) => line !== ''))

  void asking.run(async () => {
    const told = await app.ask({ type: 'learnFrom', conversationId, messageId })
    proposal = told
    name = told.name
    text = told.steps.join('\n')
  })

  const learn = () =>
    void asking.run(async () => {
      const numbered = steps.map((step, at) => `${at + 1}. ${step}`).join('\n')
      await app.ask({
        type: 'putSkill',
        skill: { id: newId(), name: name.trim(), about: proposal?.about || name.trim(), text: numbered, icon: 'book', color: agent.color, version: 0, agentIds: [agent.id] },
      })
      onclose()
    })
</script>

<Ask title={t.sharing.learnTitle(agent.name)} {onclose}>
  {#if proposal}
    <label class="flex flex-col gap-2">
      <span class="font-medium">{t.form.name}</span>
      <input class="control h-12 max-mid:text-16" autocomplete="off" bind:value={name} />
    </label>
    <div class="flex flex-col gap-1">
      <h3 class="font-medium">{t.sharing.how}</h3>
      {#if changing}
        <textarea class="control min-h-32 resize-y py-3.5 max-mid:text-16" aria-label={t.sharing.how} bind:value={text}></textarea>
      {:else}
        <ol class="flex flex-col">
          {#each steps as step, at (at)}
            <li class="flex min-h-8.5 items-center gap-2.5">
              <span class="flex size-6 flex-none items-center justify-center rounded-full bg-field text-13 font-semibold" aria-hidden="true">{at + 1}</span>
              <span class="min-w-0 flex-1 [overflow-wrap:anywhere]">{step}</span>
            </li>
          {/each}
        </ol>
        <Button class="mt-2 flex h-11 items-center gap-2 self-start px-4" onclick={() => (changing = true)}><Icon name="pencil" size={16} />{t.sharing.changeText}</Button>
      {/if}
    </div>
  {:else if !asking.failure}
    <span class="self-center"><Spinner label={t.sharing.learning} /></span>
  {/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.sharing.notNow}</Button>
    <Button look="strong" class="h-10 px-4.5" aria-busy={asking.busy} onclick={proposal && name.trim() && steps.length > 0 ? learn : undefined}>{t.sharing.learnIt}</Button>
  {/snippet}
</Ask>
