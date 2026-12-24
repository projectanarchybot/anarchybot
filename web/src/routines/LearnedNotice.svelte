<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Routines } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import { RecipeAnswer } from './answerRecipe.svelte'
  import LearnedBox from './LearnedBox.svelte'

  /** Told once, in the conversation of the routine, that it learned to do without its bot. */
  let { conversationId }: { conversationId: string } = $props()

  const app = useApp()
  const words = t.routinesPage.learned
  let routines = $state.raw<Routines>()
  const answer = new RecipeAnswer(app, (latest) => (routines = latest))
  const routine = $derived(routines?.list.find((one) => one.conversationId === conversationId && one.learned?.state === 'active' && one.learned.notice))

  $effect(() => {
    // Another number means that a routine changed.
    void app.workspace?.routinesRev
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest),
      () => {},
    )
  })
</script>

{#if routine && app.participates}
  <LearnedBox agent={app.agent(routine.agentId)} state="done" label={words.activeTitle} title={routine.name} note={words.equalTimes}>
    {#if answer.failure}<Alert>{answer.failure}</Alert>{/if}
    <p class="text-15 leading-[23px]">{words.notice}</p>
    <div class="flex gap-2">
      <Button look="strong" class="h-11 flex-1" onclick={() => answer.say(routine.id, true)}>{words.fine}</Button>
      <Button class="h-11 flex-1" onclick={() => answer.say(routine.id, false)}>{words.undo}</Button>
    </div>
  </LearnedBox>
{/if}
