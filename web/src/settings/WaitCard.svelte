<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { RequestWaits } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  /** How long a request waits, and the e-mail about one that waits long. */
  const HOUR = 3_600_000
  const DAY = 24 * HOUR
  const OFFERED = [HOUR, 6 * HOUR, DAY, 3 * DAY, 7 * DAY]

  const app = useApp()
  const asking = new Asking()
  let waits = $state.raw<RequestWaits>()

  const load = async () => (waits = await app.ask({ type: 'requestWaits' }))
  void asking.run(load)

  // The server's own time is offered too, where it is none of these.
  const times = $derived([...new Set([...OFFERED, waits?.lasts ?? HOUR])].sort((a, b) => a - b))
  const said = (lasts: number) => (lasts >= DAY && lasts % DAY === 0 ? t.standing.days(lasts / DAY) : t.standing.hours(Math.max(1, Math.round(lasts / HOUR))))

  function choose(lasts: number, mail: boolean) {
    void asking.run(async () => {
      await app.ask({ type: 'setRequestWaits', lasts, mail })
      await load()
    })
  }
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#if waits}
  <section class="card flex-none gap-3! rounded-3xl! p-5!">
    <Field label={t.standing.wait}>
      {#snippet children(field)}
        <Select {...field} class="w-full" value={String(waits!.lasts)} onchoose={(chosen) => choose(Number(chosen), waits!.mail)}>
          {#each times as lasts (lasts)}<option value={String(lasts)}>{said(lasts)}</option>{/each}
        </Select>
      {/snippet}
    </Field>
    <!-- The e-mail goes half way through a short wait, so that it still finds the request open. -->
    <SwitchLine
      name={t.standing.mail}
      help={!waits.mailAccount ? t.standing.noMail : waits.lasts < 2 * HOUR ? t.standing.afterHalf : t.standing.afterHour}
      disabled={!waits.mailAccount && !waits.mail}
      get={() => waits!.mail}
      set={(mail) => choose(waits!.lasts, mail)}
    />
  </section>
{/if}
