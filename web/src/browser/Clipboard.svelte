<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import { hangUnder } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Popover from '../ui/Popover.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import type { BrowserSession } from './session.svelte'

  type Props = { session: BrowserSession; center: () => void }
  let { session, center }: Props = $props()

  const id = $props.id()
  let opener = $state<HTMLElement>()
  let menu = $state<HTMLElement>()
  /** Only where a finger is what points. */
  const fingers = matchMedia('(pointer: coarse)').matches

  function paste() {
    menu?.hidePopover()
    void session.paste()
  }

  function copy() {
    menu?.hidePopover()
    session.copy()
  }
</script>

<span class="flex flex-none" bind:this={opener}>
  <IconButton icon={more.copy} label={t.browser.tools} size={36} popovertarget={id} />
</span>

<Popover {id} style="--width: 280px" sheet bind:element={menu} onbeforetoggle={(event) => event.newState === 'open' && menu && opener && hangUnder(menu, opener)}>
  <div class="flex flex-col gap-2 p-1">
    <Button class="h-11" onclick={paste}>{t.browser.paste}</Button>
    <Button class="h-11" onclick={copy}>{t.browser.copy}</Button>
    {#if fingers}
      <div class="px-2">
        <SwitchLine name={t.browser.pointer} get={() => session.pointing} set={(on) => (session.pointing = on)} />
      </div>
      <Button look="quiet" class="h-11" onclick={center}>{t.browser.center}</Button>
    {/if}
  </div>
</Popover>
