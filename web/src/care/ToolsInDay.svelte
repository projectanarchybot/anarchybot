<script lang="ts">
  import { onMount } from 'svelte'
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { ToolsInDay } from '../lib/protocol'
  import { toolNames } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import Window from '../ui/Window.svelte'

  type Tool = ToolsInDay['tools'][number]

  const app = useApp()
  const asking = new Asking()
  let kept = $state.raw<ToolsInDay>()
  /** The one whose newer version is told of. */
  let seen = $state.raw<Tool>()

  onMount(() => void asking.run(async () => (kept = await app.ask({ type: 'toolsInDay' }))))

  /** As people call a version: without what only tells its repairs apart. */
  const short = (version: string) => version.split('.').slice(0, 2).join('.')
  const named = ({ engine, version }: Tool) => `${toolNames[engine]} ${short(version)}`

  function detail({ failed, changedAt }: Tool): string {
    if (failed !== undefined) return t.care.inDay.failed
    return changedAt === undefined ? t.care.inDay.unchanged : t.care.inDay.changed(dayOf(changedAt, now()), timeOfDay(changedAt))
  }

  const turn = (on: boolean) => void asking.inTurn(on, async () => (kept = await app.ask({ type: 'setToolsInDay', on })))
</script>

<!-- Nothing is told where the tools run elsewhere, or none is here. -->
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#if kept && kept.tools.length > 0}
  <section class="flex flex-col gap-3 border-t border-line pt-3" aria-label={t.care.inDay.title}>
    <div class="flex items-center gap-3">
      <IconTile icon={more.packageCheck} tone="green" />
      <h3 class="min-w-0 flex-1 text-16 font-semibold">{t.care.inDay.title}</h3>
      <Switch aria-label={t.care.inDay.title} bind:checked={() => kept?.on ?? false, turn} />
    </div>
    <ul class="flex flex-col gap-3">
      {#each kept.tools as tool (tool.engine)}
        <PlaceRow title={named(tool)} detail={detail(tool)}>
          {#snippet start()}<BrandMark src={markOf(tool.engine)} />{/snippet}
          {#snippet end()}
            {#if tool.failed !== undefined}
              <Button look="quiet" class="h-11 px-3" onclick={() => (seen = tool)}>{t.care.inDay.see}</Button>
            {:else if kept?.on}
              <Tag tone="green">{t.care.inDay.current}</Tag>
            {/if}
          {/snippet}
        </PlaceRow>
      {/each}
    </ul>
  </section>
{/if}

{#if seen?.failed !== undefined}
  <Window title={named(seen)} onclose={() => (seen = undefined)}>
    <p>{t.care.inDay.why(seen.failed, seen.version)}</p>
    {#snippet actions()}
      <Button look="quiet" onclick={() => (seen = undefined)}>{t.close}</Button>
    {/snippet}
  </Window>
{/if}
