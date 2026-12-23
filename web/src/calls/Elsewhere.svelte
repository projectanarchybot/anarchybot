<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Phone } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Pill from '../ui/Pill.svelte'
  import { takeCall } from './session.svelte'

  /** The call the person has on another device, which can be brought to this one. */
  let { ongoing }: { ongoing: NonNullable<Phone['ongoing']> } = $props()

  const app = useApp()
  const agent = $derived(app.agent(ongoing.agentId))
  let now = $state(Date.now())

  $effect(() => {
    const clock = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(clock)
  })
</script>

<Pill lit>
  <Bot {agent} size={40} state="listening" />
  <div class="flex min-w-0 flex-1 flex-col">
    <span class="truncate text-14 leading-5 font-semibold text-white">{ongoing.phone ? t.call.onPhone : t.call.onComputer}</span>
    <span class="text-13 text-pill-green tabular-nums">{stopwatch(Math.max(0, now - ongoing.since))}</span>
  </div>
  <Button look="light" class="h-11 px-4" onclick={() => takeCall(app, ongoing)}>{t.call.bringHere}</Button>
</Pill>
