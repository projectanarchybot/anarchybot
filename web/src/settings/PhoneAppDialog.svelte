<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { PhoneInstall } from '../lib/protocol'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'
  import Segmented from '../ui/Segmented.svelte'

  let { links, onclose }: { links: PhoneInstall; onclose: () => void } = $props()

  const titleId = $props.id()
  let phone = $state<'android' | 'iphone'>(untrack(() => (links.android ? 'android' : 'iphone')))
  // On the phone itself the app is one touch away; from a computer it is said what to do there.
  const said = $derived.by(() => {
    const words = t.notices
    if (phone === 'android') return narrow.current ? words.phoneAppThen : words.phoneAppOnPhone
    return narrow.current ? words.phoneAppIphone : words.phoneAppOnIphone
  })
</script>

<!-- Who gets the app there comes in by the account: nothing is read by a camera or typed. -->
<Modal labelledby={titleId} width={420} {onclose}>
  <DialogHeader title={t.notices.phoneApp} id={titleId} {onclose} />
  <div class="flex min-h-0 flex-col items-center gap-4 overflow-y-auto px-6 pb-6 max-mid:px-5">
    {#if narrow.current}
      <a class="finger flex h-11 items-center rounded-full surface px-4.5 font-medium" href={links[phone]!.open} target="_blank" rel="noreferrer">
        {phone === 'android' ? t.notices.phoneAppGet : t.notices.phoneAppOpen}
      </a>
    {/if}
    {#if links.android && links.iphone}
      <Segmented label={t.notices.phoneApp} options={[{ value: 'android', label: 'Android' }, { value: 'iphone', label: 'iPhone' }]} bind:value={phone} fill />
    {/if}
    <p class="w-full text-13 text-muted">{said}</p>
  </div>
</Modal>
