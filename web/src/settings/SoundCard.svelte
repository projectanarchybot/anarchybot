<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Chime } from '../lib/protocol'
  import { play } from '../lib/sounds.svelte'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** The sound heard when a bot finishes, the same on every device of the person. */
  const app = useApp()
  const asking = new Asking()
  const way = $derived(app.order.way ?? {})
  const chosen = $derived<Chime | 'off'>(way.sounds ? (way.sound ?? 'bell') : 'off')
  const options = (['off', 'bell', 'drop', 'ring'] as const).map((value) => ({ value, label: t.notices.chimes[value] }))

  function choose(sound: Chime | 'off') {
    const set = sound === 'off' ? { sounds: false } : { sounds: true, sound }
    // Heard at once, and the touch that chose it lets the browser make sounds from now on.
    if (sound !== 'off') play('done', sound)
    // In turn, so that one made right after the other is not lost.
    void asking.inTurn(set, () => app.ask({ type: 'way', set }))
  }
</script>

<SettingsCard group="som">
  <p class="text-13 text-muted">{t.notices.chimeHelp}</p>
  <Segmented label={t.settingsPage.groups.som} apart {options} bind:value={() => chosen, choose}>
    {#snippet lead(one)}
      {#if one !== 'off'}<Icon name={one === chosen ? 'check' : 'play'} size={14} />{/if}
    {/snippet}
  </Segmented>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</SettingsCard>
