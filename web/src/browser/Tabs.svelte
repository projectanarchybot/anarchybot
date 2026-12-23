<script lang="ts">
  import type { BrowserCommand, BrowserTab } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import { hangUnder } from '../ui/hang'
  import Icon from '../ui/Icon.svelte'
  import Popover from '../ui/Popover.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import TabList from './TabList.svelte'

  type Props = { tabs: BrowserTab[]; whole: boolean; send: (command: BrowserCommand) => void }
  let { tabs, whole, send }: Props = $props()

  const id = $props.id()
  let opener = $state<HTMLButtonElement>()
  let menu = $state<HTMLElement>()
</script>

<button
  bind:this={opener}
  type="button"
  class="flex size-9 flex-none items-center justify-center rounded-full"
  aria-label={t.browser.tabs(tabs.length)}
  title={t.browser.tabs(tabs.length)}
  popovertarget={id}
>
  <span class="flex size-5 items-center justify-center rounded-[6px] border-2 border-current text-11 font-bold" aria-hidden="true">{tabs.length}</span>
</button>

<Popover {id} style="--width: 340px" sheet bind:element={menu} onbeforetoggle={(event) => event.newState === 'open' && menu && opener && hangUnder(menu, opener)}>
  <div class="flex flex-col gap-2 p-1">
    <TabList {tabs} {send} />
    <Button class="flex h-11 items-center justify-center gap-2" onclick={() => send({ type: 'newTab' })}>
      <Icon name="plus" size={16} />{t.browser.newTab}
    </Button>
    <div class="px-2">
      <SwitchLine name={t.browser.whole} get={() => whole} set={(on) => send({ type: 'whole', on })} />
    </div>
  </div>
</Popover>
