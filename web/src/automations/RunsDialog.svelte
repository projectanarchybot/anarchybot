<script lang="ts">
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { AutomationRun } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Modal from '../ui/Modal.svelte'
  import { moment, reasonOf } from './words'

  type Props = { runs: AutomationRun[]; engine: string; onclose: () => void }
  let { runs, engine, onclose }: Props = $props()

  const DOTS: Record<AutomationRun['state'], string> = {
    pending: 'bg-outline',
    running: 'bg-blue',
    waiting: 'bg-orange',
    done: 'bg-green',
    failed: 'bg-red',
    stopped: 'bg-outline',
    skipped: 'bg-outline',
  }

  const titleId = $props.id()
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  <div class="flex min-h-0 flex-col gap-3 overflow-y-auto p-6">
    <h2 class="text-18 font-semibold" id={titleId}>{t.automations.latest}</h2>
    <ul class="flex flex-col">
      {#each runs as run, at (at)}
        <li class="flex min-h-11 items-center gap-2.5 text-14">
          <span class={['size-2 flex-none rounded-full', DOTS[run.state]]}></span>
          <span class="flex min-w-0 flex-1 flex-col">
            <span>{moment(run.at, now())}: {t.automations.states[run.state]}</span>
            {#if run.state === 'failed'}<span class="text-13 text-muted">{reasonOf(run, engine)}</span>{/if}
          </span>
          {#if run.conversationId}
            <a class="flex h-11 flex-none items-center font-medium text-blue-ink underline" href={conversationHref(run.conversationId)}>{t.automations.open}</a>
          {/if}
        </li>
      {/each}
    </ul>
  </div>
</Modal>
