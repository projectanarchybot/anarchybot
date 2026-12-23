<!-- The agenda of a meeting going on: what was talked about, what is being now and what comes. -->
<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Meeting, MeetingTopic } from '../lib/protocol'
  import Icon from '../ui/Icon.svelte'

  type Props = { meeting: Meeting }
  let { meeting }: Props = $props()

  const app = useApp()

  function under(topic: MeetingTopic): string {
    const owner = topic.agentId ? app.agent(topic.agentId).name : t.meetings.everyone
    if (topic.state === 'now') return t.meetings.now(owner)
    if (topic.state === 'next') return owner
    const decided = meeting.points.find((point) => point.kind === 'decided' && point.topic === topic.title)
    return decided?.text ?? `${owner}, ${t.meetings.short(topic.minutes)}`
  }
</script>

<ol class="flex flex-col gap-0.5">
  {#each meeting.topics as topic, at (topic.id)}
    <li class={['flex min-h-13 items-center gap-3 rounded-2xl px-2.5', topic.state === 'now' && 'bg-field']} aria-current={topic.state === 'now' ? 'step' : undefined}>
      {#if topic.state === 'done'}
        <span class="flex size-6 flex-none items-center justify-center rounded-full bg-green text-white"><Icon name="check" size={14} /></span>
      {:else}
        <span class={['flex size-6 flex-none items-center justify-center rounded-full border-[1.5px] text-12 font-semibold tabular-nums', topic.state === 'now' ? 'border-ink' : 'border-outline']}>{at + 1}</span>
      {/if}
      <span class="flex min-w-0 flex-1 flex-col">
        <span class={['truncate leading-[19px]', topic.state === 'now' ? 'font-semibold' : 'font-medium', topic.state === 'done' && 'text-muted']}>{topic.title}</span>
        <span class="truncate text-13 text-muted">{under(topic)}</span>
      </span>
    </li>
  {/each}
</ol>
