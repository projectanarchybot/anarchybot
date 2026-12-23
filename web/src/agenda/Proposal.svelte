<script lang="ts">
  import AnswerButtons from '../conversation/AnswerButtons.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { timeOfDay } from '../lib/format'
  import { weekdayName } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Request } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import type { Proposed } from './week'

  type Props = { request: Request; proposed: Proposed }
  let { request, proposed }: Props = $props()

  const app = useApp()
  const id = $props.id()
  const agent = $derived(app.agent(request.agentId))
  const asking = $derived({ add: t.agendaPage.mayAdd, change: t.agendaPage.mayChange, remove: t.agendaPage.mayRemove }[proposed.kind])
  const day = $derived(weekdayName(proposed.startAt))
  const when = $derived(
    proposed.allDay ? `${day}, ${t.agendaPage.allDay.toLowerCase()}` : `${day}, ${t.agendaPage.between(timeOfDay(proposed.startAt), timeOfDay(proposed.endAt))}`,
  )
  /** Where room is short, what it is stands in the place of the reason. */
  const short = $derived(`${proposed.title}, ${proposed.allDay ? day.toLowerCase() : t.agendaPage.at(day.toLowerCase(), timeOfDay(proposed.startAt))}`)
</script>

<article class="flex flex-none flex-col gap-3.5 rounded-[24px] bg-panel p-4.5 max-mid:gap-3 max-mid:rounded-[22px] max-mid:p-4 max-mid:border-[1.5px] max-mid:border-orange mid:border mid:border-line" aria-labelledby={id}>
  <div class="flex items-center gap-3">
    <Bot {agent} size={44} state="waiting" />
    <div class="min-w-0 flex-1">
      <h2 class="text-16 font-semibold" {id}>{asking}</h2>
      <p class="text-13 font-medium text-orange-ink">{narrow.current ? short : when}</p>
    </div>
  </div>
  {#if !narrow.current}
    <p class="[overflow-wrap:anywhere]">{proposed.title}. {request.approval.reason ?? ''}</p>
  {/if}
  <AnswerButtons approval={request.approval} conversationId={request.conversationId} pair={{ allow: t.agendaPage.yes[proposed.kind], refuse: t.agendaPage.no }} />
</article>
