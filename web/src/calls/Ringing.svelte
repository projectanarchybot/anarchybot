<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Phone } from '../lib/protocol'
  import { modal } from '../ui/modal'
  import { more } from '../ui/moreIcons'
  import Pill from '../ui/Pill.svelte'
  import Control from './Control.svelte'
  import Face from './Face.svelte'
  import { answerCall } from './session.svelte'

  /** A bot calls: who it is, and nothing of what about, until the person answers. */
  let { ringing }: { ringing: NonNullable<Phone['ringing']> } = $props()

  const app = useApp()
  const agent = $derived(app.agent(ringing.agentId))
  const still = { state: 'speaking', muted: true, heardLevel: 0, spokenLevel: 0 } as const

  function decline() {
    void app.ask({ type: 'callDecline', ringId: ringing.id }).catch(() => undefined)
  }

  // Two soft beeps again and again. A page nobody touched yet is not let make a sound, and rings mute.
  $effect(() => {
    const context = new AudioContext()
    function beep(after: number) {
      const note = context.createOscillator()
      const loudness = context.createGain()
      const at = context.currentTime + after
      note.frequency.value = 660
      loudness.gain.setValueAtTime(0.12, at)
      loudness.gain.exponentialRampToValueAtTime(0.001, at + 0.3)
      note.connect(loudness).connect(context.destination)
      note.start(at)
      note.stop(at + 0.3)
    }
    function ring() {
      beep(0)
      beep(0.4)
    }
    ring()
    const clock = setInterval(ring, 2500)
    return () => {
      clearInterval(clock)
      void context.close()
    }
  })
</script>

<dialog
  class="m-0 h-dvh max-h-none w-full max-w-none border-0 bg-panel p-0 text-ink"
  aria-labelledby="ringing"
  {@attach modal}
  oncancel={(event) => event.preventDefault()}
>
  <div class="flex h-full flex-col items-center justify-center gap-5 px-3 pt-6 pb-[max(24px,env(safe-area-inset-bottom))]">
    <div class="flex min-h-0 flex-1 flex-col items-center justify-center gap-5">
      <Face {agent} call={still} />
      <!-- The focus starts here, so that a key pressed by chance neither answers nor puts off. -->
      <h2 id="ringing" class="text-center text-[24px] leading-[34px] font-medium outline-none" tabindex="-1" data-autofocus>{t.call.ringing(agent.name)}</h2>
    </div>
    <Pill lit island>
      <Control icon={more.phoneOff} label={t.call.notNow} press={decline} look="bg-red text-white" />
      <Control icon={more.phone} label={t.call.answer} press={() => answerCall(app, ringing)} look="bg-green text-white" />
    </Pill>
  </div>
</dialog>
