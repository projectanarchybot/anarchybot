<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Adjustment } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { automationHref, routineHref } from '../lib/route'
  import { planOf } from '../routines/plan'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  /** The record that answers "why did you do that", with what can be done about it. */
  let { shown }: { shown: Adjustment } = $props()

  const app = useApp()
  // `why:{kind}:{id}`, the id being the rest.
  const [, kind = '', ...rest] = $derived(shown.setting.split(':'))
  const id = $derived(rest.join(':'))
  const href = $derived(kind === 'routine' ? routineHref(id) : kind === 'automation' ? automationHref(id) : undefined)
  const look = $derived(
    kind === 'routine'
      ? ({ icon: 'alarmClock', color: 'blue' } as const)
      : kind === 'automation'
        ? ({ icon: 'zap', color: 'orange' } as const)
        : ({ icon: 'messageCircle', color: 'green' } as const),
  )
  let done = $state<'undone' | 'stopped'>()
  let failure = $state<string>()

  async function act(what: 'undone' | 'stopped') {
    failure = undefined
    try {
      if (what === 'undone') await app.ask({ type: 'undoItem', id })
      else if (kind === 'automation') await app.ask({ type: 'setAutomation', id, on: false })
      else {
        const routine = (await app.ask({ type: 'routines' })).list.find((one) => one.id === id)
        if (routine) await app.ask({ type: 'putRoutine', routine: { ...planOf(routine), on: false } })
      }
      done = what
    } catch (error) {
      failure = why(error)
    }
  }
</script>

<div class="flex min-h-16 items-center gap-3 rounded-[18px] bg-field px-3">
  <Icon name={look.icon} color={look.color} size={32} />
  <div class="min-w-0 flex-1">
    <p class="truncate text-14 leading-5 font-semibold">{shown.name}</p>
    <p class="truncate text-13 leading-[18px] text-muted" role="status">
      {done === 'undone' ? t.adjust.undone : done === 'stopped' ? t.care.stoppedIt : shown.after}
    </p>
  </div>
  {#if href}
    <Button look="strong" class="h-11 px-4" aria-label="{t.adjust.open}: {shown.name}" onclick={() => (location.hash = href)}>
      {t.adjust.open}
    </Button>
  {/if}
</div>
{#if app.participates && !done && (kind === 'thing' || href)}
  <div class="flex gap-2">
    {#if kind === 'thing'}<Button class="h-11 px-4" onclick={() => void act('undone')}>{t.adjust.undo}</Button>{/if}
    {#if href}<Button look="quiet" class="h-11 px-2" onclick={() => void act('stopped')}>{t.care.never}</Button>{/if}
  </div>
{/if}
{#if failure}<Alert>{failure}</Alert>{/if}
