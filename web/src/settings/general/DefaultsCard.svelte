<script lang="ts">
  import { t } from '../../lib/page-texts'
  import type { BotDefaults, BotWay, Workspace } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import ItemRow from '../ItemRow.svelte'
  import SettingsCard from '../SettingsCard.svelte'
  import DefaultDialog from './DefaultDialog.svelte'
  import type { GeneralSettings } from './general.svelte'
  import Rule from './Rule.svelte'

  type Props = { general: GeneralSettings; defaults: BotDefaults; workspace: Workspace }
  let { general, defaults, workspace }: Props = $props()

  const WAYS = [
    ['account', t.general.account],
    ['web', t.general.web],
    ['files', t.general.files],
  ] as const

  let changing = $state<BotWay['way']>()

  function open(way: BotWay['way']) {
    general.asking.failure = undefined
    changing = way
  }
</script>

<SettingsCard group="padrao">
  {#if general.asking.failure && !changing}<Alert>{general.asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-3">
    {#each WAYS as [way, title], index (way)}
      {#if index > 0}<Rule />{/if}
      <ItemRow {title} detail={t.general.followedBy(defaults.follow[way], defaults.bots.length)} wrap>
        {#snippet end()}
          <Button class="h-11 px-4" aria-label={t.general.seeNamed(title)} onclick={() => open(way)}>{t.general.see}</Button>
        {/snippet}
      </ItemRow>
    {/each}
  </ul>
  {#if defaults.canUndo}
    <Button look="quiet" class="h-11 self-start px-2" onclick={() => void general.change({ type: 'undoBotDefault' })}>{t.general.undo}</Button>
  {/if}
</SettingsCard>

{#if changing}
  <DefaultDialog {general} {defaults} {workspace} way={changing} onclose={() => (changing = undefined)} />
{/if}
