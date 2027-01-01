<!-- For a noisy place: only what is said while the button is held is heard. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import type { CallSession } from './session.svelte'

  let { call }: { call: CallSession } = $props()
</script>

<div class="flex w-full max-w-105 flex-col items-center gap-4 rounded-[26px] bg-pill p-5 text-center text-white">
  <div>
    <p class="text-16 font-semibold">{t.call.holdTitle}</p>
    <p id="hold-hint" class="text-13 opacity-80">{t.call.holdHint}</p>
  </div>
  <!-- A screen reader and Enter only click, which holds and lets go in turn. -->
  <button
    type="button"
    data-hold
    class={[
      'flex size-21 touch-none items-center justify-center rounded-full bg-white text-[#101214] select-none [-webkit-touch-callout:none] motion-safe:transition-transform',
      call.holding && 'scale-110',
    ]}
    aria-label={t.call.hold}
    aria-describedby="hold-hint"
    aria-pressed={call.holding}
    onpointerdown={(event) => {
      if (event.button !== 0) return
      event.currentTarget.setPointerCapture(event.pointerId)
      call.press()
    }}
    onpointerup={() => call.release()}
    onpointercancel={() => call.release()}
    onlostpointercapture={() => call.release()}
    oncontextmenu={(event) => event.preventDefault()}
    onclick={(event) => {
      if (event.detail !== 0) return
      if (call.holding) call.release()
      else call.press()
    }}
  >
    <Icon name="mic" size={32} />
  </button>
</div>
