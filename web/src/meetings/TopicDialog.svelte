<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../lib/page-texts'
  import type { Agent, MeetingEdit } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'

  type Topic = MeetingEdit['topics'][number]
  type Props = {
    /** Absent for a new one. */
    topic?: Topic
    /** Who sits in the meeting. */
    bots: Agent[]
    onsave: (topic: Topic) => void
    /** Absent for a new one and for the only one, which stays. */
    onremove?: () => void
    /** Moves it one line up or down, where there is room to. */
    onup?: () => void
    ondown?: () => void
    onclose: () => void
  }
  let { topic, bots, onsave, onremove, onup, ondown, onclose }: Props = $props()

  let title = $state(untrack(() => topic?.title ?? ''))
  let agentId = $state(untrack(() => topic?.agentId ?? ''))
  let minutes = $state(untrack(() => topic?.minutes ?? 3))

  function save() {
    if (title.trim() === '') return
    onsave({ id: topic?.id, title: title.trim(), agentId: agentId || undefined, minutes: Math.min(120, Math.max(1, Math.round(minutes) || 1)) })
  }
</script>

<Dialog title={t.meetings.topic} submitLabel={t.form.save} width={440} {onclose} onsubmit={save}>
  {#snippet aside()}
    {#if onremove}<Button look="quiet" onclick={onremove}>{t.meetings.remove}</Button>{/if}
  {/snippet}
  <div class="flex flex-col gap-4">
    <Field label={t.meetings.topicName}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" required data-autofocus maxlength="120" {...field} bind:value={title} />
      {/snippet}
    </Field>
    <Field label={t.meetings.whose}>
      {#snippet children(field)}
        <Select value={agentId} onchoose={(id) => (agentId = id)} {...field}>
          <option value="">{t.meetings.everyone}</option>
          {#each bots as bot (bot.id)}
            <option value={bot.id}>{bot.name}</option>
          {/each}
        </Select>
      {/snippet}
    </Field>
    <Field label={t.meetings.minutes}>
      {#snippet children(field)}
        <input class="control h-12 tabular-nums max-mid:text-16" type="number" min="1" max="120" required {...field} bind:value={minutes} />
      {/snippet}
    </Field>
    {#if onup || ondown}
      <div class="flex gap-2">
        {#if onup}<Button class="h-11 px-4" onclick={onup}>{t.board.up}</Button>{/if}
        {#if ondown}<Button class="h-11 px-4" onclick={ondown}>{t.board.down}</Button>{/if}
      </div>
    {/if}
  </div>
</Dialog>
