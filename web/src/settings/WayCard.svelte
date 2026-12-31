<script lang="ts">
  import { touch, useApp } from '../lib/app.svelte'
  import { shownApps } from '../lib/apps'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { OwnWayChange } from '../lib/protocol'
  import { play } from '../lib/sounds.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Select from '../ui/Select.svelte'
  import { marked } from './finding.svelte'
  import Rule from './general/Rule.svelte'
  import SwitchRow from './general/SwitchRow.svelte'
  import ItemRow from './ItemRow.svelte'

  /** How this person has the program: the screen it opens on, the short sounds and the keys. */
  const app = useApp()
  const id = $props.id()
  const asking = new Asking()
  const way = $derived(app.order.way ?? {})
  // Home, the conversations and what else is in the bar of this person.
  const screens = $derived(shownApps(app.advanced, app.bar, app.linked).filter((one) => one.key !== 'apps'))

  // In turn, so that one made right after the other is not lost.
  const set = (change: OwnWayChange) => void asking.inTurn(change, () => app.ask({ type: 'way', set: change }))

  function setSounds(on: boolean) {
    set({ sounds: on })
    // Heard at once, and the touch that turned it on lets the browser make sounds from now on.
    if (on) play('done')
  }
</script>

<section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby={id} tabindex="-1" {@attach marked('jeito')}>
  <div class="flex items-center gap-3">
    <IconTile icon="house" tone="blue" />
    <h2 class="min-w-0 flex-1 text-16 font-semibold" {id}>{t.way.title}</h2>
  </div>
  <ul class="flex flex-col gap-3">
    <ItemRow title={t.way.opens} detail={t.way.opensHelp} wrap wholeTitle>
      {#snippet end()}
        <Select look="chip" aria-label={t.way.opens} value={way.opens ?? 'inicio'} onchoose={(opens) => set({ opens })}>
          {#each screens as one (one.key)}<option value={one.key}>{t.apps[one.key]}</option>{/each}
        </Select>
      {/snippet}
    </ItemRow>
    <Rule />
    <SwitchRow title={t.way.sounds} help={t.way.soundsHelp} on={way.sounds ?? false} set={setSounds} />
    <!-- A phone has no keys. -->
    {#if !touch.current}
      <Rule />
      <ItemRow title={t.way.keys} detail={t.way.keysHelp} wrap wholeTitle>
        {#snippet end()}<Button class="h-10 flex-none px-4" aria-label={`${t.way.see}: ${t.way.keys}`} onclick={() => (app.keysShown = true)}>{t.way.see}</Button>{/snippet}
      </ItemRow>
    {/if}
  </ul>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</section>
