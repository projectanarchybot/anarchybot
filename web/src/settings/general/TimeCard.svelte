<script lang="ts">
  import { now as clock } from '../../lib/clock.svelte'
  import { t } from '../../lib/page-texts'
  import type { General } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Select from '../../ui/Select.svelte'
  import SettingsCard from '../SettingsCard.svelte'
  import type { GeneralSettings } from './general.svelte'

  type Props = { general: GeneralSettings; time: General['time'] }
  let { general, time }: Props = $props()

  const AUTOMATIC = 'auto'
  const zones = Intl.supportedValuesOf('timeZone')
  const id = $props.id()

  const zone = $derived(time.zone ?? Intl.DateTimeFormat().resolvedOptions().timeZone)
  const hour = $derived(new Intl.DateTimeFormat(t.language, { timeZone: zone, hour: '2-digit', minute: '2-digit' }).format(clock()))
  /** As people call the clock, without saying it is one: "Brasília". */
  const place = $derived.by(() => {
    const parts = new Intl.DateTimeFormat(t.language, { timeZone: zone, timeZoneName: 'longGeneric' }).formatToParts(clock())
    const named = parts.find((part) => part.type === 'timeZoneName')?.value ?? zone
    return named.replace(/^Horário (Padrão )?(de |do |da )?/, '').replace(/ (Standard )?Time$/, '')
  })
  const chosen = $derived(time.fixed ?? AUTOMATIC)
  const written = (one: string) => one.replaceAll('_', ' ')
</script>

<SettingsCard group="horario">
  {#if general.asking.failure}<Alert>{general.asking.failure}</Alert>{/if}
  <div class="flex flex-col gap-2">
    <label class="leading-5 font-medium" for={id}>{t.general.zone}</label>
    <Select
      {id}
      value={chosen}
      onchoose={(picked) => void general.change({ type: 'setTimeZone', zone: picked === AUTOMATIC ? null : picked })}
    >
      <option value={AUTOMATIC}>{t.general.zoneAuto(place)}</option>
      {#each zones as one (one)}
        <option value={one}>{written(one)}</option>
      {/each}
      {#if time.fixed && !zones.includes(time.fixed)}<option value={time.fixed}>{written(time.fixed)}</option>{/if}
    </Select>
    <p class="text-13 text-muted">{t.general.zoneHelp(hour)}</p>
  </div>
</SettingsCard>
