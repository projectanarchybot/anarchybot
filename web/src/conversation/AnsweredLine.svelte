<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { daysBetween, timeOfDay } from '../lib/format'
  import { dayAndTime } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Approval } from '../lib/protocol'
  import IconTile from '../ui/IconTile.svelte'
  import Tag from '../ui/Tag.svelte'
  import { sends } from './describe'
  import { headOf, iconOf } from './told'

  /** A request that is over: what it gave, and where it came from. */
  let { approval }: { approval: Approval } = $props()

  const app = useApp()
  const allowed = $derived(approval.answer !== 'refuse' && approval.answer !== 'expired')

  const from = $derived.by(() => {
    const origin = approval.origin
    if (!origin) return undefined
    if (origin.from === 'routine') return t.settled.routine(origin.name)
    if (origin.from === 'flow') return t.settled.flow(origin.name)
    const time = daysBetween(origin.at, Date.now()) === 0 ? timeOfDay(origin.at) : dayAndTime(origin.at, Date.now())
    const other = app.otherPerson(origin.person)
    return other ? t.settled.of(other, time) : t.settled.yours(time)
  })
  const under = $derived.by(() => {
    const other = allowed ? app.otherPerson(approval.by) : undefined
    return [from, other && t.allowedBy(other)].filter(Boolean).join(' · ')
  })

  const tag = $derived.by((): { tone: 'field' | 'green' | 'red'; text: string } => {
    if (approval.answer === 'expired') return { tone: 'field', text: t.answers.expired }
    if (!allowed) return { tone: 'field', text: t.settled.notRun }
    if (approval.worked === false) return { tone: 'red', text: t.settled.failed }
    // Allowed, and not yet heard of how it ended.
    if (approval.worked === undefined) return { tone: 'field', text: t.answers.once }
    return { tone: 'green', text: sends(approval) || approval.target === 'mail_send' ? t.settled.sent : t.settled.done }
  })
</script>

<div class="flex items-center gap-3 rounded-2xl surface px-4 py-2.5">
  <IconTile icon={iconOf(approval)} tone={approval.kind === 'pay' ? 'green' : 'blue'} size={36} />
  <div class="min-w-0 flex-1">
    <p class="truncate font-medium">{headOf(approval)}</p>
    {#if under}<p class="truncate text-13 text-muted">{under}</p>{/if}
  </div>
  <Tag tone={tag.tone}>{tag.text}</Tag>
</div>
