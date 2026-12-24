<!-- What a meeting going on has agreed on so far. -->
<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { Meeting, MeetingPoint } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { dueDay } from './words'

  type Props = { meeting: Meeting }
  let { meeting }: Props = $props()

  const app = useApp()
  const agreed = $derived(meeting.points.filter((point) => point.kind !== 'open'))

  function under(point: MeetingPoint): string {
    const due = point.due && dueDay(point.due, roughNow())
    const name = point.agentId ? app.agent(point.agentId).name : point.person
    if (!name) return due ?? ''
    return due ? t.meetings.until(name, due) : name
  }
</script>

{#if agreed.length === 0}
  <p class="text-13 text-muted">{t.meetings.nothingAgreed}</p>
{:else}
  <ul>
    {#each agreed as point (point.id)}
      <li class="flex min-h-14 items-center gap-3">
        {#if point.agentId}
          <Bot agent={app.agent(point.agentId)} size={36} />
        {:else}
          <IconTile icon="check" tone="field" size={36} />
        {/if}
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate leading-[19px] font-medium">{point.text}</span>
          <span class="truncate text-13 text-muted">{under(point)}</span>
        </span>
      </li>
    {/each}
  </ul>
{/if}
