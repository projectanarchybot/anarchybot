<script lang="ts">
  import { untrack } from 'svelte'
  import { choosable } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Automation, AutomationPlan, Automations, CallAddress, FolderChange, Workspace } from '../lib/protocol'
  import { automationHref, NEW_AUTOMATION_ID, newId } from '../lib/route'
  import Tabs from '../shell/Tabs.svelte'
  import Alert from '../ui/Alert.svelte'
  import AutomationList from './AutomationList.svelte'
  import Editor from './Editor.svelte'
  import { newPlan } from './plan'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const changing = new Asking()

  const asked = latest(() => {
    // Asked again whenever one changes or runs.
    void workspace.automationsRev
    return () => app.ask({ type: 'automations' })
  })
  /** What this screen just changed, until the server is asked again. */
  let changed = $state.raw<Automations>()
  $effect(() => {
    if (asked.value) changed = undefined
  })
  const shown = $derived(changed ?? asked.value)
  const automations = $derived(shown?.list)
  const own = $derived({ watches: shown?.watches ?? [], places: shown?.places ?? [] })

  /** The example being filled in. */
  let example = $state.raw<AutomationPlan>()
  /** Told once by the server: here so that the editor of a new automation can give way to its own. */
  let told = $state.raw<{ id: string; address: CallAddress }>()

  const id = $derived(app.route.page === 'automations' ? app.route.id : undefined)
  /** With room beside the list, the first is open until another is chosen. */
  const current = $derived(id ?? (narrow.current ? undefined : automations?.[0]?.id))
  const selected = $derived(automations?.find((one) => one.id === current))
  const open = $derived(selected !== undefined || current === NEW_AUTOMATION_ID)
  const start = $derived.by(() => {
    if (current !== NEW_AUTOMATION_ID) return undefined
    // Only the address and the example make another one: the team changing does not lose what is being written.
    return example ?? untrack(() => newPlan(newId(), choosable(workspace.agents)[0]?.id ?? ''))
  })

  // An example is filled in only until the person goes elsewhere.
  $effect(() => {
    if (current !== NEW_AUTOMATION_ID) example = undefined
  })

  function use(plan: AutomationPlan) {
    example = plan
    location.assign(automationHref(NEW_AUTOMATION_ID))
  }

  function arrange(change: FolderChange) {
    void changing.inTurn(change, async () => (changed = await app.ask({ type: 'automationFolders', change })))
  }

  function turn(automation: Automation, on: boolean) {
    void changing.inTurn([automation.id, on], async () => (changed = await app.ask({ type: 'setAutomation', id: automation.id, on })))
  }
</script>

{#if !narrow.current || !open}
  <div class="flex min-h-0 min-w-0 flex-col max-mid:h-full max-mid:flex-1 mid:w-88 mid:flex-none wide:w-107">
    {#if asked.failure || changing.failure}<Alert>{asked.failure ?? changing.failure}</Alert>{/if}
    <AutomationList {workspace} {automations} selected={current} folders={shown?.folders ?? []} onfolders={arrange} onturn={turn} onexample={use} />
    {#if narrow.current}<Tabs />{/if}
  </div>
{/if}
{#if open}
  <!-- Another editor for another one, and for another example. -->
  {#key `${current} ${start?.id}`}
    <Editor
      {workspace}
      automation={selected}
      start={start ?? newPlan('', '')}
      {own}
      folders={shown?.folders ?? []}
      onfolders={arrange}
      address={told?.id === current ? told?.address : undefined}
      onaddress={(of, address) => (told = { id: of, address })}
      onchange={(next) => (changed = next)}
    />
  {/key}
{:else if !narrow.current}
  <section class="flex min-w-0 flex-1 items-center justify-center rounded-[24px] surface px-8">
    <p class="max-w-90 text-center text-muted">{t.automations.choose}</p>
  </section>
{/if}
