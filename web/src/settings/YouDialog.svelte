<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { toBase64 } from '../lib/base64'
  import { t } from '../lib/page-texts'
  import type { InitialColor } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import ColorPicker from '../ui/ColorPicker.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Face from '../ui/Face.svelte'
  import Field from '../ui/Field.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import Icon from '../ui/Icon.svelte'
  import CropPhoto from './CropPhoto.svelte'
  import YouActions from './YouActions.svelte'

  /** What a person writes about themselves: photo or colour, name, and what the bots call them. */
  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const COLORS: readonly InitialColor[] = ['pink', 'blue', 'violet', 'green', 'orange', 'red']

  const app = useApp()
  const asking = new Asking()
  const titleId = $props.id()
  // Opened as it was, which stays while it is written.
  const kept = untrack(() => app.faceOf())
  const keptSrc = untrack(() => kept && app.faceAddress(kept))

  let name = $state(kept?.name ?? '')
  let callsMe = $state(untrack(() => app.workspace?.modes?.find((one) => one.personId === app.person)?.callsMe ?? ''))
  let color = $state(kept?.color)
  /** A photo not kept yet, `null` when the one kept is taken away, and nothing when it stays. */
  let photo = $state.raw<{ bytes: Blob; url: string } | null>()
  let cropping = $state.raw<ImageBitmap>()
  let picker = $state<HTMLInputElement>()
  let unreadable = $state(false)
  let nameless = $state(false)
  /** Back from the photo, the focus returns to the button that opened it. */
  let back = false

  const shown = $derived(photo === undefined ? keptSrc : photo?.url)

  function drop() {
    if (photo) URL.revokeObjectURL(photo.url)
  }
  onDestroy(drop)

  async function take(input: HTMLInputElement) {
    const file = input.files?.[0]
    input.value = ''
    if (!file) return
    unreadable = false
    try {
      cropping = await createImageBitmap(file, { imageOrientation: 'from-image' })
    } catch {
      unreadable = true
    }
  }

  function use(bytes: Blob) {
    drop()
    photo = { bytes, url: URL.createObjectURL(bytes) }
    leaveCrop()
  }

  function leaveCrop() {
    back = true
    cropping = undefined
  }

  async function save(event: SubmitEvent) {
    event.preventDefault()
    // Who has a name keeps one.
    nameless = name.trim() === '' && !!kept?.name
    if (nameless) return
    const done = await asking.run(async () => {
      const made = photo ? toBase64(new Uint8Array(await photo.bytes.arrayBuffer())) : undefined
      await app.ask({ type: 'setMe', name: name.trim(), callsMe: callsMe.trim(), color, photo: made, dropPhoto: photo === null })
    })
    if (done) onclose()
  }
</script>

<!-- Closing gives up what was not saved, as the other windows do. Escape goes back from the photo first. -->
<Modal labelledby={titleId} width={420} onclose={() => (cropping ? leaveCrop() : onclose())}>
  {#if cropping}
    <DialogHeader id={titleId} title={t.youCard.adjust} onclose={leaveCrop} />
    <CropPhoto
      source={cropping}
      onuse={use}
      oncancel={leaveCrop}
      onfail={() => {
        leaveCrop()
        unreadable = true
      }}
    />
  {:else}
    <DialogHeader id={titleId} title={t.youCard.title} {onclose} />
    <form class="flex min-h-0 flex-col" novalidate onsubmit={(event) => void save(event)}>
      <div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-6 pb-4 max-mid:px-5">
        <div class="flex flex-none flex-col items-center gap-3">
          <Face name={name.trim() || (kept?.name ?? '')} {color} src={shown} size={104} />
          <div class="flex gap-2">
            <Button class="flex h-11 items-center gap-2 px-4" onclick={() => picker?.click()} {@attach (button: HTMLElement) => void (back && button.focus())}>
              {#if !shown}<Icon name={more.camera} size={18} />{/if}
              {shown ? t.youCard.changePhoto : t.youCard.putPhoto}
            </Button>
            {#if shown}
              <Button
                look="quiet"
                class="h-11 px-4"
                onclick={() => {
                  drop()
                  photo = keptSrc ? null : undefined
                }}>{t.youCard.dropPhoto}</Button
              >
            {/if}
          </div>
          <input class="hidden" type="file" accept="image/jpeg,image/png,image/webp" aria-label={t.youCard.putPhoto} bind:this={picker} onchange={(event) => void take(event.currentTarget)} />
        </div>
        {#if unreadable}<Alert>{t.youCard.photoFailed}</Alert>{/if}
        {#if !shown}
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
        {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      </div>
      <YouActions label={t.form.save} busy={asking.busy} oncancel={onclose} />
    </form>
  {/if}
</Modal>
