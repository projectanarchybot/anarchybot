<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { PhoneInstall } from '../lib/protocol'
  import CameraCode from '../ui/CameraCode.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'
  import Segmented from '../ui/Segmented.svelte'

  let { links, onclose }: { links: PhoneInstall; onclose: () => void } = $props()

  const titleId = $props.id()
  let phone = $state<'android' | 'iphone'>(untrack(() => (links.android ? 'android' : 'iphone')))
  const link = $derived(links[phone]!)
</script>

<!-- Only opens the page where the app is installed: who opens it comes in by the account. -->
<Modal labelledby={titleId} width={420} {onclose}>
  <DialogHeader title={t.notices.phoneApp} id={titleId} {onclose} />
  <div class="flex min-h-0 flex-col items-center gap-4 overflow-y-auto px-6 pb-6 max-mid:px-5">
    <!-- On a phone the picture would be read by the same screen: the link is touched there. -->
    {#if narrow.current}
      <a class="finger flex h-11 items-center rounded-full surface px-4.5 font-medium" href={link.open} target="_blank" rel="noreferrer">
        {phone === 'android' ? t.notices.phoneAppGet : t.notices.phoneAppOpen}
      </a>
    {:else}
      <CameraCode {link} label={t.notices.phoneAppCode} />
    {/if}
    {#if links.android && links.iphone}
      <Segmented label={t.notices.phoneApp} options={[{ value: 'android', label: 'Android' }, { value: 'iphone', label: 'iPhone' }]} bind:value={phone} fill />
    {/if}
    <p class="w-full text-13 text-muted">{phone === 'android' ? t.notices.phoneAppThen : t.notices.phoneAppIphone}</p>
  </div>
</Modal>
