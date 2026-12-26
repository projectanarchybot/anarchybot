<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { MutedKind, MuteSpan } from '../lib/protocol'
  import Dialog from '../ui/Dialog.svelte'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { kind: MutedKind; id: string; name: string; onclose: () => void }
  let { kind, id, name, onclose }: Props = $props()

  const app = useApp()
  let lasting = $state<MuteSpan>('today')
  let what = $state<'everything' | 'routines'>('everything')

  function mute() {
    onclose()
    // A refusal is already logged by the connection, and the notices go on as they were.
    void app.ask({ type: 'mute', kind, id, lasting, routines: what === 'routines' }).catch(() => {})
  }
</script>

<Dialog title={t.contacts.muteTitle(name)} submitLabel={t.contacts.mute} width={420} {onclose} onsubmit={mute}>
  <div class="flex flex-col gap-3.5">
    <Segmented
      label={t.contacts.what}
      fill
      options={[
        { value: 'everything', label: t.contacts.everything },
        { value: 'routines', label: t.contacts.routinesOnly },
      ]}
      bind:value={what}
    />
    <Segmented
      label={t.contacts.lasting}
      fill
      options={[
        { value: 'hour', label: t.contacts.hour },
        { value: 'today', label: t.contacts.today },
        { value: 'always', label: t.contacts.always },
      ]}
      bind:value={lasting}
    />
    <p class="text-13 leading-[19px] text-muted">{t.contacts.stillAsks}</p>
  </div>
</Dialog>
