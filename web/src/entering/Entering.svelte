<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { CODE_DIGITS, codeDigits, enter, type Entry } from '../lib/session'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import EntryCard from './EntryCard.svelte'

  /** `expired` says this browser was in before. */
  type Props = { expired: boolean }
  let { expired }: Props = $props()

  const app = useApp()
  const id = $props.id()
  const errorId = `${id}-error`

  let code = $state('')
  let busy = $state(false)
  let outcome = $state.raw<Entry>()
  let field = $state<HTMLInputElement>()

  const wait = $derived(outcome?.is === 'locked' ? Math.max(0, Math.ceil((outcome.until - now()) / 1000)) : 0)
  const problem = $derived.by(() => {
    if (outcome?.is === 'wrong') return t.enter.wrong
    if (outcome?.is === 'unreachable') return t.enter.unreachable
    return wait > 0 ? t.enter.tooMany(wait) : undefined
  })

  function type() {
    if (!field) return
    code = codeDigits(field.value)
    field.value = code
    if (outcome?.is !== 'locked') outcome = undefined
  }

  /** Typing goes on where it stopped, wherever the press landed. */
  const toEnd = () => field?.setSelectionRange(code.length, code.length)

  async function submit() {
    if (code.length < CODE_DIGITS || busy || wait > 0) return
    busy = true
    outcome = await enter(code)
    // The screen gives way once the server welcomes this tab, so the button stays busy until then.
    if (outcome.is === 'in') return app.reconnect()
    busy = false
    if (outcome.is === 'wrong') code = ''
    field?.focus()
  }
</script>

<EntryCard title={expired ? t.enter.expired : t.enter.title} ask={expired ? t.enter.again : t.enter.ask} onsubmit={() => void submit()}>
  <div class="flex flex-col gap-2">
    <!-- One field, so typing, pasting, erasing and filling in work as anywhere. Six boxes draw it. -->
    <div class={['code', problem && 'refused']}>
      <label class="sr-only" for={id}>{t.enter.code}</label>
      <input
        {id}
        {@attach (input) => input.focus()}
        bind:this={field}
        value={code}
        type="text"
        inputmode="numeric"
        autocomplete="one-time-code"
        aria-invalid={problem !== undefined}
        aria-describedby={problem ? errorId : undefined}
        oninput={type}
        onfocus={toEnd}
        onclick={toEnd}
        onkeyup={toEnd}
      />
      {#each { length: CODE_DIGITS }, index (index)}
        <span class={['digit', index === code.length && 'next']} aria-hidden="true">{code[index] ?? ''}</span>
      {/each}
    </div>
    {#if problem}<p class="text-13 text-red-ink" id={errorId} role="alert">{problem}</p>{/if}
  </div>

  <Button look="strong" type="submit" class="h-13 text-16" disabled={code.length < CODE_DIGITS || wait > 0} aria-busy={busy}>
    {t.enter.button}
  </Button>
  {#if !narrow.current}<p class="text-13 text-muted">{t.enter.link}</p>{/if}
</EntryCard>

<style>
  .code {
    position: relative;
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 8px;
  }

  input {
    position: absolute;
    inset: 0;
    width: 100%;
    border: 0;
    background: transparent;
    color: transparent;
    caret-color: transparent;
    /* Large enough that a phone does not zoom in on focus. */
    font-size: calc(16px * var(--letters, 1));
    outline: none;
  }

  input::selection {
    background: transparent;
  }

  .digit {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 68px;
    border: 1px solid var(--outline);
    border-radius: 18px;
    background: var(--field);
    font-size: calc(28px * var(--letters, 1));
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }

  input:focus ~ .next {
    border: 2px solid var(--blue);
  }

  input:focus ~ .next::before {
    width: 2px;
    height: 28px;
    background: var(--blue);
    content: '';
  }

  .refused .digit {
    border-color: var(--red);
  }

  @media (width < 820px) {
    .code {
      gap: 6px;
    }

    .digit {
      height: 60px;
      border-radius: 16px;
      font-size: calc(24px * var(--letters, 1));
    }
  }
</style>
