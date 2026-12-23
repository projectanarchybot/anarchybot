<script lang="ts">
  import { t } from '../../lib/page-texts'
  import Alert from '../../ui/Alert.svelte'
  import Bot from '../../ui/Bot.svelte'
  import Button from '../../ui/Button.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import type { GeneralSettings } from './general.svelte'

  type Props = { general: GeneralSettings; onclose: () => void }
  let { general, onclose }: Props = $props()

  const app = $derived(general.app)

  async function restart(atOnce: boolean) {
    if (await general.change({ type: 'restart', atOnce })) onclose()
  }
</script>

<Dialog title={t.general.restartAsk} submitLabel={t.general.wait} busy={general.asking.busy} {onclose} onsubmit={() => void restart(false)}>
  {#snippet middle()}
    <Button class="h-10 px-4.5 max-mid:h-13" onclick={() => void restart(true)}>{t.general.now}</Button>
  {/snippet}
  <div class="flex flex-col gap-3.5">
    {#if general.asking.failure}<Alert>{general.asking.failure}</Alert>{/if}
    <ul class="flex flex-col gap-2">
      {#each general.now?.atWork ?? [] as work, index (index)}
        {const agent = $derived(app.agent(work.agentId))}
        <li class="flex items-center gap-3 rounded-2xl bg-field px-3.5 py-2.5">
          <Bot {agent} size={36} state="working" />
          <span class="min-w-0 flex-1">
            <span class="block leading-5 font-semibold">{t.general.atWork(agent.name, work.title)}</span>
            <span class="block text-13 text-muted">{t.general.goesOn}</span>
          </span>
        </li>
      {/each}
    </ul>
    <p class="text-15 text-muted">{t.general.restartText}</p>
  </div>
</Dialog>
