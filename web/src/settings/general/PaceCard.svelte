<script lang="ts">
  import { computerSaid } from '../../lib/computer'
  import { useApp } from '../../lib/app.svelte'
  import { t } from '../../lib/page-texts'
  import type { General, Pace } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import Segmented from '../../ui/Segmented.svelte'
  import ItemRow from '../ItemRow.svelte'
  import SettingsCard from '../SettingsCard.svelte'
  import type { GeneralSettings } from './general.svelte'
  import Rule from './Rule.svelte'
  import SwitchRow from './SwitchRow.svelte'

  type Props = { general: GeneralSettings; state: NonNullable<General['pace']> }
  let { general, state: shown }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  const AUTOMATIC = 'auto'
  const COUNTS = [1, 2, 4, 8]

  let changing = $state(false)
  let picked = $state(AUTOMATIC)

  const pace = $derived<Pace>({ atOnce: shown.atOnce, planFirst: shown.planFirst, learns: shown.learns, outsideOnTouch: shown.outsideOnTouch, shortcuts: shown.shortcuts })
  /** One picked by talking is among them too. */
  const counts = $derived([...new Set([...COUNTS, ...(shown.atOnce === null ? [] : [shown.atOnce])])].sort((a, b) => a - b))
  const options = $derived([
    { value: AUTOMATIC, label: t.general.automatic },
    ...counts.map((count) => ({ value: String(count), label: String(count) })),
  ])

  const set = (change: Partial<Pace>) => general.change({ type: 'setPace', pace: { ...pace, ...change } })

  function open() {
    picked = shown.atOnce === null ? AUTOMATIC : String(shown.atOnce)
    general.asking.failure = undefined
    changing = true
  }

  async function save() {
    if (await set({ atOnce: picked === AUTOMATIC ? null : Number(picked) })) changing = false
  }
</script>

<SettingsCard group="ritmo">
  {#if general.asking.failure && !changing}<Alert>{general.asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-3">
    <ItemRow title={t.general.atOnce} detail={shown.atOnce === null ? t.general.automaticHere(shown.automatic, computer.in) : t.general.botsAtOnce(shown.atOnce)} wrap>
      {#snippet end()}
        <Button class="h-11 px-4" aria-label={t.general.changeAtOnce} onclick={open}>{t.tight.change}</Button>
      {/snippet}
    </ItemRow>
    <Rule />
    <SwitchRow title={t.general.planFirst} help={t.general.planFirstHelp} on={shown.planFirst} set={(on) => void set({ planFirst: on })} />
    <Rule />
    <SwitchRow title={t.general.learns} help={t.general.learnsHelp} on={shown.learns} set={(on) => void set({ learns: on })} />
    <Rule />
    <SwitchRow
      title={t.general.outside}
      help={t.general.outsideHelp}
      on={shown.outsideOnTouch}
      set={(on) => void set({ outsideOnTouch: on }).then((done) => done && location.reload())}
    />
    <Rule />
    <SwitchRow title={t.general.shortcuts} help={t.general.shortcutsHelp} on={shown.shortcuts} set={(on) => void set({ shortcuts: on })} />
  </ul>
</SettingsCard>

{#if changing}
  <Dialog title={t.general.atOnce} submitLabel={t.form.save} onclose={() => (changing = false)} onsubmit={() => void save()}>
    <div class="flex flex-col gap-4">
      {#if general.asking.failure}<Alert>{general.asking.failure}</Alert>{/if}
      <p class="text-15 text-muted">{t.general.atOnceAsk}</p>
      <Segmented label={t.general.atOnce} fill {options} bind:value={picked} />
    </div>
  </Dialog>
{/if}
