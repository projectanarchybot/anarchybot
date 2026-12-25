<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AnswerReport } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** The answers people reported. Nothing is shown while there is none. */
  const app = useApp()
  const asking = new Asking()

  let reports = $state.raw<AnswerReport[]>([])

  onMount(() => void asking.run(async () => (reports = await app.ask({ type: 'answerReports' }))))

  const close = (id: number) => void asking.run(async () => (reports = await app.ask({ type: 'closeAnswerReport', id })))

  const headline = (one: AnswerReport) => t.report.from(one.bot, one.by || t.report.owner)
  /** What is copied to be sent on by hand: nothing of it leaves the server by itself. */
  const written = (one: AnswerReport) => [headline(one), `${t.report.reasons[one.reason]}. ${one.note}`.trim(), one.text].join('\n\n')
</script>

{#if reports.length > 0}
  <SettingsCard group="denuncias">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <ul class="flex flex-col gap-4">
      {#each reports as one (one.id)}
        <li class="flex flex-col gap-2">
          <p class="font-medium">{headline(one)}</p>
          <p class="text-13 text-muted">{longDay(one.at)} · {t.report.reasons[one.reason]}{one.note ? `: ${one.note}` : ''}</p>
          <p class="max-h-40 overflow-y-auto rounded-2xl bg-field px-4 py-3 text-13 whitespace-pre-wrap [overflow-wrap:anywhere]">{one.text}</p>
          <div class="flex gap-2">
            <CopyButton text={written(one)} label={t.report.copy} spelled />
            <Button class="h-11 px-4" inert={asking.busy} onclick={() => close(one.id)}>{t.report.done}</Button>
          </div>
        </li>
      {/each}
    </ul>
  </SettingsCard>
{/if}
