<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { Asking } from '../lib/asking.svelte'
  import { list } from '../lib/format'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { toolNames } from '../lib/texts'
  import EngineList from '../engines/EngineList.svelte'
  import Alert from '../ui/Alert.svelte'
  import Logo from '../ui/Logo.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import AgentStep from './AgentStep.svelte'
  import FolderStep from './FolderStep.svelte'
  import Step from './Step.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const loading = new Asking()
  if (!app.settings) void loading.run(() => app.change({ type: 'settings' }))

  const engines = $derived(app.settings?.engines ?? [])
  const connected = $derived(engines.filter((engine) => engine.account))
  const agents = $derived(choosable(workspace.agents))
  const done = $derived({
    model: connected.length > 0 && {
      title: t.first.modelDone,
      choice: list(connected.map((engine) => toolNames[engine.engine])),
    },
    folder: workspace.project && { title: t.first.folderDone, choice: workspace.project.name },
    agent: agents.length > 0 && { title: t.first.agentDone, choice: list(agents.map((agent) => agent.name)) },
  })
  const current = $derived(!done.model ? 1 : !done.folder ? 2 : 3)
</script>

<main class="flex h-full w-full flex-col overflow-y-auto">
  <div class="m-auto flex w-full max-w-360 flex-col gap-10 px-18 py-8 max-mid:h-full max-mid:gap-3 max-mid:px-4 max-mid:py-4">
    <div class="flex items-center gap-2.5 max-mid:hidden"><Logo /><span class="text-18 font-semibold">anarchy</span></div>
    <div class="flex flex-col gap-2">
      <h1 class="text-34 font-semibold text-balance max-mid:text-28">{t.first.title}</h1>
      <p class="text-16 text-muted max-mid:hidden">{t.first.later}</p>
    </div>
    <div class="flex items-start gap-4 max-mid:flex-col max-mid:items-stretch max-mid:gap-3">
      <Step number={1} title={t.first.model} detail={t.first.modelDetail} done={done.model || undefined} current={current === 1}>
        {#if loading.failure}<Alert>{loading.failure}</Alert>{/if}
        {#if app.settings}
          <EngineList settings={app.settings} />
        {:else if loading.busy}
          <Spinner label={t.settingsPage.loading} />
        {/if}
      </Step>
      <Step number={2} title={t.first.folder} detail={t.first.folderDetail} done={done.folder} current={current === 2}>
        <FolderStep {workspace} />
      </Step>
      <Step number={3} title={t.first.agent} detail={t.first.agentDetail} done={done.agent || undefined} current={current === 3 && !done.agent}>
        {#if !done.agent}<AgentStep {workspace} connected={connected[0]?.engine} />{/if}
      </Step>
    </div>
  </div>
</main>
