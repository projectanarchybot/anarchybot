<script lang="ts">
  import { t } from '../../lib/page-texts'
  import type { RunningProgram } from '../../lib/protocol'
  import Bot from '../../ui/Bot.svelte'
  import Button from '../../ui/Button.svelte'
  import IconTile from '../../ui/IconTile.svelte'
  import SettingsCard from '../SettingsCard.svelte'
  import type { GeneralSettings } from './general.svelte'

  type Props = { general: GeneralSettings; running: RunningProgram[] }
  let { general, running }: Props = $props()

  const app = $derived(general.app)

  /** In the largest unit that says something of it. */
  function lasting(seconds: number): string {
    if (seconds < 3600) return `${Math.max(1, Math.floor(seconds / 60))} min`
    return seconds < 86_400 ? `${Math.floor(seconds / 3600)} h` : `${Math.floor(seconds / 86_400)} d`
  }
</script>

<SettingsCard group="rodando">
  {#if running.length === 0}
    <p class="text-13 text-muted">{t.general.nothingRunning}</p>
  {:else}
    <ul class="flex flex-col gap-3">
      {#each running as program (program.pid)}
        {const agent = $derived(program.agentId === undefined ? undefined : app.agent(program.agentId))}
        <li class="flex items-center gap-3 rounded-2xl bg-field px-3.5 py-2">
          {#if agent}<Bot {agent} size={36} state="working" />{:else}<IconTile icon="play" tone="field" />{/if}
          <span class="min-w-0 flex-1">
            <span class="line-clamp-2 leading-5 font-semibold wrap-anywhere" title={program.command}>{program.command}</span>
            <span class="block truncate text-13 text-muted">{t.general.runningSince(agent?.name ?? t.general.aBot, lasting(program.seconds))}</span>
          </span>
          <Button
            class="h-11 px-4"
            aria-label={t.general.stopNamed(program.command)}
            onclick={() => void general.change({ type: 'stopProgram', pid: program.pid })}
          >
            {t.general.stop}
          </Button>
        </li>
      {/each}
    </ul>
  {/if}
</SettingsCard>
