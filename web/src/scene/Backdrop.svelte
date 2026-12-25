<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { Scene } from '../lib/protocol'
  import { isNight, keep, known, photoOf, sceneOf, tried } from './choice.svelte'
  import { dark } from './dark.svelte'
  import SceneArt from './SceneArt.svelte'
  import { SCENE_PARTS, type ScenePart } from './scenes'

  /**
   * `top` of the menu, the `band` of height left in it, the head of the `phone` screen, and
   * `behind` the whole of the first page. Each is drawn only where the way chosen wants it.
   */
  type Props = { place: 'top' | 'band' | 'phone' | 'behind' }
  let { place }: Props = $props()

  const app = useApp()
  const background = $derived(known(app.background))
  const choice = $derived(tried.choice ?? background)
  const time = $derived(new Date(roughNow()))
  const night = $derived(isNight(choice.hour, dark(), time))
  const photo = $derived(photoOf(app, background))
  const scene = $derived(sceneOf(choice, photo !== undefined, time))
  const home = $derived(app.route.page === 'home' || app.route.page === 'share')
  const shown = $derived(
    !choice.plain &&
      (place === 'behind'
        ? choice.way === 'home'
        : place === 'band'
          ? choice.way === 'menu' || (choice.way === 'home' && !home)
          : choice.way === 'top'),
  )

  /** The scene that came: the one before stays until the next is here. */
  let loaded = $state.raw<{ scene: Scene; part: ScenePart }>()
  $effect(() => {
    const wanted = scene
    void SCENE_PARTS[wanted]().then((part) => {
      if (wanted === scene) loaded = { scene: wanted, part }
    })
  })

  // The colour of the menu and of what is read on it, kept for the first paint of the next opening.
  $effect(() => {
    if (app.background) keep(app.background)
    if (choice.plain) return window.showBackdrop({ tone: 'plain', way: choice.way })
    if (!loaded) return
    const { menu, end, light, ink } = loaded.part.look(night)
    const color = loaded.scene === 'photo' ? (photo?.color ?? menu) : menu
    window.showBackdrop({ tone: light ? 'light' : 'dark', way: choice.way, color, end: end ?? color, ink })
  })

  // While the scene is behind the page, the menu is glass over it.
  $effect(() => {
    if (place !== 'behind' || !shown) return
    document.documentElement.dataset.behind = ''
    return () => delete document.documentElement.dataset.behind
  })

  const FRAMES = {
    top: { w: 296, h: 172, u: 1, sky: true, class: 'absolute inset-x-0 top-0 -z-10 h-43' },
    phone: { w: 390, h: 196, u: 1, sky: true, class: 'absolute -inset-x-3.5 -top-2 -z-10 h-49' },
    band: { w: 296, h: 200, u: 1, sky: false, class: 'absolute inset-x-0 bottom-0 h-50 max-h-full [mask-image:linear-gradient(to_bottom,transparent,black_48px)]' },
    behind: { w: 1440, h: 900, u: 2.7, sky: true, class: 'fixed inset-0 -z-10' },
    head: { w: 390, h: 136, u: 1, sky: true, class: 'absolute inset-x-0 top-0 -z-10 h-34' },
  }
  // On a phone only the head of the first page shows around its card: the scene is drawn to it.
  const frame = $derived(FRAMES[place === 'behind' && narrow.current ? 'head' : place])
</script>

{#if shown && loaded}
  <div class={['pointer-events-none overflow-hidden', frame.class]} data-scene={loaded.scene}>
    <SceneArt part={loaded.part} w={frame.w} h={frame.h} u={frame.u} sky={frame.sky} {night} />
  </div>
{/if}
