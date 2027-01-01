<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Attachment } from 'svelte/attachments'
  import { narrow } from './lib/app.svelte'
  import { appOf, type AppKey } from './lib/apps'
  import { t } from './lib/page-texts'
  import Tabs from './shell/Tabs.svelte'
  import AppIcon from './ui/AppIcon.svelte'
  import IconButton from './ui/IconButton.svelte'

  type Props = {
    title?: string
    /** The page of an app has its drawing, its name and the sentence that says what it is for. */
    app?: AppKey
    /** Said under the title where there is room. */
    note?: string
    /** Where the way back leads, on a screen that has one. */
    back?: string
    /** At the end of the line of the title. */
    aside?: Snippet
    /** What is under begins closer to the title, on a screen with room. */
    close?: boolean
    /** The wider margins of a page of cards. */
    roomy?: boolean
    /** Where the title takes the focus when the screen changes to it. */
    arrive?: Attachment<HTMLElement>
    children: Snippet
  }
  let { title, app, note, back, aside, close = false, roomy = false, arrive, children }: Props = $props()

  const name = $derived(title ?? (app ? t.apps[app] : ''))
  const said = $derived(note ?? (app ? t.appNotes[app] : undefined))
</script>

<!-- A section of the app: its title, what scrolls under it, and on a phone the bar of sections. -->
<div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <header class={['flex flex-none items-center gap-2 px-7 py-6 max-mid:px-4 max-mid:py-3', close && 'mid:pt-5.25 mid:pb-3.5', roomy && 'mid:px-8 mid:pt-7 mid:pb-3.5']}>
      {#if back}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={back} />{/if}
      <!-- A section reached from another, with the way back, has the smaller title on a phone. -->
      {#if app}<span class="mr-2 flex max-mid:hidden"><AppIcon app={appOf(app)} /></span>{/if}
      <div class="min-w-0 flex-1">
        <h1 class={['text-28 font-semibold outline-none', back && 'max-mid:text-22']} tabindex={arrive ? -1 : undefined} {@attach arrive}>{name}</h1>
        {#if said && !narrow.current}<p class={app ? 'text-15 text-muted' : 'text-muted'}>{said}</p>{/if}
      </div>
      {@render aside?.()}
    </header>
    <div class={['min-h-0 flex-1 overflow-y-auto px-7 pb-7 max-mid:px-4 max-mid:pb-2', roomy && 'mid:px-8 mid:pb-6']}>{@render children()}</div>
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>
