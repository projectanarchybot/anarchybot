<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { parse } from '../lib/markdown-blocks'
  import { t } from '../lib/page-texts'
  import type { ApartAnswer } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import { more } from '../ui/moreIcons'

  /** What bots told only this person, where it was said. */
  type Props = { conversation: ConversationView; answers: ApartAnswer[] }
  let { conversation, answers }: Props = $props()

  const app = useApp()
  /** The one being shown or taken out, so that it is done once. */
  let going = $state<string>()

  async function settle(type: 'showApart' | 'dropApart', id: string) {
    going = id
    conversation.notice = undefined
    try {
      await app.ask({ type, id })
    } catch (error) {
      conversation.notice = why(error)
    }
    going = undefined
  }
</script>

{#each answers as answer (answer.id)}
  {const agent = $derived(app.agent(answer.agentId))}
  <section class="flex flex-col gap-2.5 rounded-[20px] border border-outline p-4" aria-label={t.inGroup.onlyYou}>
    <p class="flex items-center gap-2 text-13 font-medium text-muted"><Icon name={more.eye} size={16} />{t.inGroup.onlyYou}</p>
    <div class="flex items-start gap-3">
      <Bot {agent} size={30} still />
      <div class="min-w-0 flex-1 [overflow-wrap:anywhere]">
        <h3 class="font-semibold">{agent.name}</h3>
        <Markdown blocks={parse(answer.text)} />
      </div>
    </div>
    <div class="flex gap-1">
      <Button class="h-9 px-3.5 max-mid:h-11" inert={going === answer.id} onclick={() => void settle('showApart', answer.id)}>{t.inGroup.showAll}</Button>
      <Button look="quiet" class="h-9 px-2.5 max-mid:h-11" inert={going === answer.id} onclick={() => void settle('dropApart', answer.id)}>{t.inGroup.takeOut}</Button>
    </div>
  </section>
{/each}
