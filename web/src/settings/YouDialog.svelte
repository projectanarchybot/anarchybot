<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { InitialColor } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import ColorPicker from '../ui/ColorPicker.svelte'
  import Face from '../ui/Face.svelte'
  import Field from '../ui/Field.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { PhotoChoice } from './photoChoice.svelte'
  import PhotoForm from './PhotoForm.svelte'
  import PhotoRow from './PhotoRow.svelte'

  /** What a person writes about themselves: photo or colour, name, and what the bots call them. */
  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const COLORS: readonly InitialColor[] = ['pink', 'blue', 'violet', 'green', 'orange', 'red']

  const app = useApp()
  const asking = new Asking()
  // Opened as it was, which stays while it is written.
  const kept = untrack(() => app.faceOf())
  const keptSrc = untrack(() => kept && app.faceAddress(kept))

  let name = $state(kept?.name ?? '')
  const mode = untrack(() => app.workspace?.modes?.find((one) => one.personId === app.person))
  let callsMe = $state(mode?.callsMe ?? '')
  let tellsReading = $state(!mode?.hidesReading)
  let color = $state(kept?.color)
  const photo = new PhotoChoice()
  let nameless = $state(false)

  async function save() {
    // Who has a name keeps one.
    nameless = name.trim() === '' && !!kept?.name
    if (nameless) return
    const done = await asking.run(async () => {
      await app.ask({ type: 'setMe', name: name.trim(), callsMe: callsMe.trim(), color, photo: await photo.made(), dropPhoto: photo.picked === null, hidesReading: !tellsReading })
    })
    if (done) onclose()
  }
</script>

<PhotoForm choice={photo} title={t.youCard.title} busy={asking.busy} {onclose} onsave={() => void save()}>
  <PhotoRow choice={photo} kept={keptSrc}>
    {#snippet preview(shown)}<Face name={name.trim() || (kept?.name ?? '')} {color} src={shown} size={104} />{/snippet}
  </PhotoRow>
  {#if !photo.shown(keptSrc)}
    <div class="flex flex-none flex-col gap-1.5">
      <span class="font-medium" aria-hidden="true">{t.youCard.color}</span>
      <ColorPicker ticked colors={COLORS} paint="initial-" names={t.youCard.colors} bind:color={() => color ?? 'pink', (chosen) => (color = chosen)} />
    </div>
  {/if}
  <Field label={t.youCard.name} error={nameless ? t.youCard.nameNeeded : undefined}>
    {#snippet children(field)}
      <input class="control h-12 flex-none max-mid:text-16" autocomplete="name" maxlength={40} {...field} bind:value={name} />
    {/snippet}
  </Field>
  <Field label={t.youCard.callsMe} help={t.youCard.callsMeHelp} helpBelow>
    {#snippet children(field)}
      <input class="control h-12 flex-none max-mid:text-16" autocomplete="off" maxlength={40} {...field} bind:value={callsMe} />
    {/snippet}
  </Field>
  <SwitchLine name={t.youCard.tellReading} help={t.youCard.tellReadingHelp} get={() => tellsReading} set={(on) => (tellsReading = on)} />
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</PhotoForm>
