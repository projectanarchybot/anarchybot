<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import { SCENES, type BackgroundChoice, type Scene } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import GrabHandle from '../ui/GrabHandle.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { isNight, known, photoOf, START, tried } from './choice.svelte'
  import { dark } from './dark.svelte'
  import { prepared } from './photo'
  import SceneArt from './SceneArt.svelte'
  import { SCENE_PARTS, type ScenePart } from './scenes'

  /** The window where the background of the menu is chosen. The menu shows the choice as it changes. */
  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const app = useApp()
  const titleId = $props.id()
  const background = $derived(known(app.background))
  const choice = $derived(tried.choice ?? background)
  const photo = $derived(photoOf(app, background))
  const night = $derived(isNight(choice.hour, dark(), new Date(roughNow())))
  const unfinished = $derived(!choice.plain && !choice.daily && choice.scene === 'photo' && !photo)

  let parts = $state.raw<Record<Scene, ScenePart>>()
  void Promise.all(SCENES.map(async (scene) => [scene, await SCENE_PARTS[scene]()] as const)).then((all) => (parts = Object.fromEntries(all) as Record<Scene, ScenePart>))

  let picker = $state<HTMLInputElement>()
  let preparing = $state(false)
  let saving = $state(false)
  let failure = $state<string>()

  const change = (over: Partial<BackgroundChoice>) => (tried.choice = { ...choice, ...over })
  const pick = (scene: Scene) => change({ scene, daily: false, plain: false })

  /** The address of a photo not kept lasts only as long as it is shown. */
  function forget() {
    if (tried.photo?.made) URL.revokeObjectURL(tried.photo.url)
  }

  // Closed by any way, the menu goes back to what is kept.
  $effect(() => () => {
    forget()
    delete tried.choice
    delete tried.photo
  })

  async function take(input: HTMLInputElement) {
    const file = input.files?.[0]
    input.value = ''
    if (!file) return
    preparing = true
    failure = undefined
    const made = await prepared(file)
    preparing = false
    if (!made) return (failure = t.background.photoFailed)
    forget()
    tried.photo = { made: made.photo, color: made.color, url: URL.createObjectURL(made.photo) }
    pick('photo')
  }

  function removePhoto() {
    forget()
    tried.photo = null
    if (choice.scene === 'photo') change({ scene: START.scene })
  }

  async function save() {
    const { way, scene, hour, daily, plain } = choice
    const saved = { way, scene, hour, daily, plain }
    saving = true
    failure = undefined
    try {
      if (tried.photo === null) await app.ask({ type: 'removeBackgroundPhoto' })
      else if (tried.photo?.made) await app.keepPhoto(tried.photo.made, tried.photo.color)
      await app.ask({ type: 'setBackground', ...saved })
      // Shown at once, without waiting to be told.
      app.background = { ...saved, photo: app.background?.photo }
      onclose()
    } catch {
      failure = t.background.saveFailed
      saving = false
    }
  }
</script>

<Modal labelledby={titleId} width={640} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <header class="flex flex-none items-center gap-2 px-6 pt-5 pb-3 max-mid:px-5">
    <h2 class="min-w-0 flex-1 text-20 font-semibold" id={titleId}>{t.background.title}</h2>
    <IconButton icon="x" label={t.close} look="outline" size={narrow.current ? 44 : 40} onclick={onclose} />
  </header>

  <div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-6 pb-5 max-mid:px-5">
    <div class="flex-none self-start max-mid:self-stretch">
      <Segmented
        label={t.background.where}
        wraps={narrow.current}
        fill={narrow.current}
        options={(['top', 'menu', 'home'] as const).map((value) => ({ value, label: t.background.ways[value] }))}
        bind:value={() => choice.way, (way) => change({ way })}
      />
    </div>

    <div class="grid flex-none grid-cols-4 gap-x-3 gap-y-4 max-mid:grid-cols-2" role="radiogroup" aria-label={t.background.scene}>
      {#each SCENES as scene (scene)}
        {const on = $derived(choice.scene === scene)}
        <label class="relative flex min-w-0 flex-col gap-2">
          <!-- A pointer on the photo asks for the file at once; the keys only choose it. -->
          <input
            type="radio"
            class="absolute inset-0 cursor-pointer appearance-none rounded-[18px]"
            name="{titleId}-scene"
            value={scene}
            checked={on}
            onchange={() => pick(scene)}
            onclick={(event) => scene === 'photo' && !photo && event.detail > 0 && picker?.click()}
          />
          <span class="pointer-events-none relative h-23 max-w-33.5 overflow-hidden rounded-[18px] max-mid:max-w-none">
            {#if parts}<SceneArt part={parts[scene]} w={134} h={92} u={0.62} {night} />{/if}
            <span class={['absolute inset-0 rounded-[18px]', on ? 'border-3 border-blue' : 'border border-line']}></span>
            {#if on}<span class="absolute top-2 right-2 flex size-6 items-center justify-center rounded-full bg-blue text-white"><Icon name="check" size={14} /></span>{/if}
          </span>
          <span class={['pointer-events-none relative truncate text-13 leading-4.5', on ? 'font-semibold' : 'font-medium']}>{t.background.scenes[scene]}</span>
        </label>
      {/each}
    </div>

    {#if photo || choice.scene === 'photo'}
      <div class="flex flex-none flex-wrap items-center gap-2">
        <Button onclick={() => picker?.click()}>{photo ? t.background.changePhoto : t.background.choosePhoto}</Button>
        {#if photo}<Button look="quiet" onclick={removePhoto}>{t.background.removePhoto}</Button>{/if}
      </div>
    {/if}
    <input class="hidden" type="file" accept="image/*" aria-label={t.background.choosePhoto} bind:this={picker} onchange={(event) => void take(event.currentTarget)} />
    <p class="text-13 text-muted empty:hidden" role="status">{preparing ? t.background.preparing : ''}</p>
    {#if failure}<Alert>{failure}</Alert>{/if}

    <div class="flex flex-none flex-col">
      <SwitchLine roomy name={t.background.hour} help={t.background.hourHelp} get={() => choice.hour} set={(hour) => change({ hour })} />
      <SwitchLine roomy name={t.background.daily} help={t.background.dailyHelp} get={() => choice.daily} set={(daily) => change({ daily, plain: false })} />
      <SwitchLine roomy name={t.background.none} help={t.background.noneHelp} get={() => choice.plain} set={(plain) => change({ plain })} />
    </div>
  </div>

  <footer class="flex flex-none justify-end gap-2 border-t border-line px-6 py-4 max-mid:px-5">
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" inert={saving || preparing || unfinished} onclick={() => void save()}>{t.form.save}</Button>
  </footer>
</Modal>
