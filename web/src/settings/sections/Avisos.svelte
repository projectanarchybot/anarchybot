<script lang="ts">
  import { narrow, useApp } from '../../lib/app.svelte'
  import { t } from '../../lib/page-texts'
  import CardRow from '../CardRow.svelte'
  import { exceptionsOf } from '../exceptions.svelte'
  import ExceptionsCard from '../ExceptionsCard.svelte'
  import NoticesCard from '../NoticesCard.svelte'
  import PlacesCard from '../PlacesCard.svelte'
  import QuietRow from '../QuietRow.svelte'
  import RowsCard from '../RowsCard.svelte'
  import SoundCard from '../SoundCard.svelte'
  import Columns from './Columns.svelte'
  import type { Part } from './part'

  let { settings, wanted, trial }: Part = $props()

  const app = useApp()
  const chime = $derived(app.order.way?.sounds ? (app.order.way.sound ?? 'bell') : 'off')
  // A phone says on the row how many there are, and asks again when its window closes.
  let seen = $state(0)
  const exceptions = exceptionsOf(app, () => seen)
</script>

{#snippet notices()}
  {#if app.owns}<NoticesCard notices={settings.notices} wanted={wanted === 'avisos'} />{/if}
{/snippet}

{#snippet places()}<PlacesCard notices={settings.notices} {trial} />{/snippet}

<!-- A phone keeps the sound and the exceptions one touch away, as rows under the hours of silence. -->
{#if narrow.current}
  {@render notices()}
  {@render places()}
  <RowsCard label={t.settingsPage.groups.silencio} name="silencio">
    <QuietRow />
    <CardRow names={['som']} title={t.settingsPage.groups.som} detail={t.notices.chimes[chime]} asked={wanted === 'som'}>
      {#snippet card()}<SoundCard />{/snippet}
    </CardRow>
    <CardRow
      names={['excecoes']}
      title={t.settingsPage.groups.excecoes}
      detail={exceptions.answered ? t.settingsSections.exceptionsCount(exceptions.own.length) : t.settingsPage.loading}
      asked={wanted === 'excecoes'}
      onclose={() => seen++}
    >
      {#snippet card()}<ExceptionsCard />{/snippet}
    </CardRow>
  </RowsCard>
{:else}
  <Columns>
    {#snippet first()}
      {@render notices()}
      <ExceptionsCard />
    {/snippet}
    {#snippet second()}
      {@render places()}
      <RowsCard label={t.settingsPage.groups.silencio} name="silencio"><QuietRow /></RowsCard>
      <SoundCard />
    {/snippet}
  </Columns>
{/if}
