<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { daysBetween, list } from '../lib/format'
  import { capitalized, shortDay, weekdayName } from '../lib/page-format'
  import type { Flow, FlowVersion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'
  import { stepName } from './flow'
  import { groupsOf, spelled } from './path'

  type Props = { flowId: string; name: string; onclose: () => void; onrestored: (flows: Flow[]) => void }
  let { flowId, name, onclose, onrestored }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const titleId = $props.id()
  let versions = $state.raw<FlowVersion[]>([])

  void asking.run(async () => (versions = await app.ask({ type: 'flowVersions', id: flowId })))

  const stepsOf = ({ steps }: FlowVersion) => steps.map((step, position) => stepName(step, t.flows.unnamed(position + 1)))

  /** What a version brought, told by what is different from the one before it. */
  function brought(version: FlowVersion, before: FlowVersion | undefined): string {
    if (!before) return version.number === 1 ? t.flows.firstVersion : t.flows.oldestVersion
    const groups = groupsOf(spelled(version.steps))
    if (groups.length > groupsOf(spelled(before.steps)).length) {
      const bots = groups.at(-1)!.members.flatMap((member) => version.steps[member]!.agentId ?? [])
      if (bots.length > 1) return t.flows.joinedUp(list(app.agentsOf([...new Set(bots)]).map((agent) => agent.name)))
    }
    const [is, was] = [stepsOf(version), stepsOf(before)]
    const added = is.filter((step) => !was.includes(step))
    const removed = was.filter((step) => !is.includes(step))
    if (added.length > 0) return removed.length > 0 ? t.flows.changed(added[0]!) : t.flows.cameIn(added[0]!)
    if (removed.length > 0) return t.flows.wentOut(removed[0]!)
    if (version.name !== before.name) return t.flows.renamed(version.name)
    const other = version.steps.findIndex((step, position) => JSON.stringify(step) !== JSON.stringify(before.steps[position]))
    return other < 0 ? t.flows.sameSteps : t.flows.changed(is[other]!)
  }

  function saved({ at, by, mine }: FlowVersion): string {
    const days = daysBetween(at, now())
    const day = days === 0 ? capitalized(t.today) : days === 1 ? capitalized(t.yesterday) : days < 7 ? weekdayName(at) : shortDay(at)
    return t.flows.savedBy(day, mine ? t.you.toLocaleLowerCase(t.language) : by)
  }

  async function restore(number: number) {
    let flows: Flow[] | undefined
    if (await asking.run(async () => (flows = await app.ask({ type: 'restoreFlow', id: flowId, number })))) {
      onrestored(flows!)
      onclose()
    }
  }
</script>

<Modal labelledby={titleId} {onclose} width={420}>
  <DialogHeader title={t.flows.versionsOf(name)} id={titleId} {onclose} />
  <div class="flex min-h-0 flex-col gap-0.5 overflow-y-auto px-6 pb-4.5 max-mid:px-5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <ol class="flex flex-col gap-0.5">
      {#each versions as version, at (version.number)}
        <li class="flex min-h-15 items-center gap-3">
          <span
            class={['flex size-9 flex-none items-center justify-center rounded-full font-semibold tabular-nums', at === 0 ? 'bg-strong text-on-strong' : 'bg-field']}
            aria-hidden="true">{version.number}</span
          >
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-semibold">{brought(version, versions[at + 1])}</span>
            <span class="truncate text-13 text-muted">{saved(version)}</span>
          </span>
          {#if at === 0}
            <span class="flex-none text-13 font-medium text-green-ink">{t.flows.inUse}</span>
          {:else if app.participates}
            <Button class="h-10 px-3.5" aria-label={t.flows.restoreVersion(version.number)} aria-busy={asking.busy} onclick={() => void restore(version.number)}>{t.flows.restore}</Button>
          {/if}
        </li>
      {/each}
    </ol>
    <p class="pt-2 text-13 text-muted">{t.flows.versionNote}</p>
  </div>
  <footer class="flex flex-none justify-end px-6 py-4.5 max-mid:px-5 max-mid:pt-0 max-mid:pb-5 mid:border-t mid:border-line">
    <Button look="strong" class={narrow.current ? 'h-13 flex-1 text-16' : 'h-10 px-4.5'} onclick={onclose}>{t.close}</Button>
  </footer>
</Modal>
