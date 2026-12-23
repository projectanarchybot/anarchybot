import { onMount } from 'svelte'
import { useApp } from '../lib/app.svelte'
import { Asking } from '../lib/asking.svelte'
import { now } from '../lib/clock.svelte'
import type { Pairing } from '../lib/protocol'
import { qr } from '../lib/qr'

/** The code that brings another device in, made as soon as it is shown. Made where a component starts. */
export class Pairer {
  app = useApp()
  asking = new Asking()
  pairing = $state.raw<Pairing & { until: number }>()
  /** In milliseconds, until the code is worth nothing. */
  left = $derived(this.pairing ? Math.max(0, this.pairing.until - now()) : 0)
  /** Absent while no address of the server reaches another device. */
  drawn = $derived(this.pairing?.url === undefined ? undefined : qr(this.pairing.url))

  constructor() {
    onMount(() => void this.make())
  }

  make = () =>
    this.asking.run(async () => {
      const made = await this.app.ask({ type: 'pair' })
      this.pairing = { ...made, until: Date.now() + made.seconds * 1000 }
    })
}
