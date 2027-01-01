<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Question, ToolsInDay } from '../lib/protocol'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import type { GeneralSettings } from '../settings/general/general.svelte'
  import SwitchRow from '../settings/general/SwitchRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import Switch from '../ui/Switch.svelte'

  /** What the server resolves by itself in the calm hour, with no bot in it. */
  let { general }: { general: GeneralSettings } = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.care.alone)
  let care = $state.raw<{ on: boolean; space: boolean }>()
  let tools = $state.raw<ToolsInDay>()
  const program = $derived(general.now?.program)

  onMount(
    () =>
      void asking.run(async () => {
        const [kept, inDay] = await Promise.all([app.ask({ type: 'careAlone' }), app.ask({ type: 'toolsInDay' })])
        care = kept
        tools = inDay
      }),
  )

  const set = (question: Extract<Question, { type: 'setCareAlone' }>) =>
    void asking.inTurn(question, async () => {
      care = await app.ask(question)
      // Turned on whole, the program and the tools come on with it.
      tools = await app.ask({ type: 'toolsInDay' })
      general.now = await app.ask({ type: 'general' })
    })

  function setProgram(on: boolean) {
    void general.change({ type: 'setSelfUpdate', on })
    if (on && program && !program.atNight) void general.change({ type: 'setUpdates', atNight: true, test: program.test })
  }

  const setTools = (on: boolean) => void asking.inTurn(on, async () => (tools = await app.ask({ type: 'setToolsInDay', on })))
</script>

<SettingsCard group="sozinho">
  {#snippet action()}
    {#if care}
      <Switch aria-label={words.title} bind:checked={() => care?.on ?? false, (on) => set({ type: 'setCareAlone', on, space: on })} />
    {/if}
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if care?.on}
    <ul class="flex flex-col gap-4">
      <!-- The image of a container is changed where it is run. -->
      {#if program && !program.contained}
        <SwitchRow strong title={words.program} help={words.programHelp} on={program.selfUpdate && program.atNight} set={setProgram} />
      {/if}
      {#if tools}
        <SwitchRow strong title={words.tools} help={words.toolsHelp} on={tools.on} set={setTools} />
      {/if}
      <SwitchRow strong title={words.space} help={words.spaceHelp} on={care.space} set={(space) => set({ type: 'setCareAlone', on: true, space })} />
    </ul>
    <p class="text-13 text-muted">{words.note}</p>
  {/if}
</SettingsCard>
