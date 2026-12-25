<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { CODE_DIGITS, codeDigits } from '../lib/session'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import { CodeEntry } from './code.svelte'
  import EntryCard from './EntryCard.svelte'

  /** `expired` says this browser was in before. */
  type Props = { expired: boolean }
  let { expired }: Props = $props()

  const id = $props.id()
  const errorId = `${id}-error`

  const entry = new CodeEntry(useApp())
  let field = $state<HTMLInputElement>()

  function type() {
    if (!field) return
    entry.code = codeDigits(field.value)
    field.value = entry.code
    if (entry.outcome?.is !== 'locked') entry.outcome = undefined
  }

  /** Typing goes on where it stopped, wherever the press landed. */
  const toEnd = () => field?.setSelectionRange(entry.code.length, entry.code.length)

  async function submit() {
    if (await entry.submit()) field?.focus()
  }
</script>

<EntryCard title={expired ? t.enter.expired : t.enter.title} ask={expired ? t.enter.again : t.enter.ask} onsubmit={() => void submit()}>
  <div class="flex flex-col gap-2">
    <!-- One field, so typing, pasting, erasing and filling in work as anywhere. Six boxes draw it. -->
    <div class={['code', entry.problem && 'refused']}>
      <label class="sr-only" for={id}>{t.enter.code}</label>
      <input
        {id}
        {@attach (input) => input.focus()}
        bind:this={field}
        value={entry.code}
        type="text"
        inputmode="numeric"
        autocomplete="one-time-code"
        aria-invalid={entry.problem !== undefined}
        aria-describedby={entry.problem ? errorId : undefined}
        oninput={type}
        onfocus={toEnd}
        onclick={toEnd}
        onkeyup={toEnd}
      />
      {#each { length: CODE_DIGITS }, index (index)}
        <span class={['digit', index === entry.code.length && 'next']} aria-hidden="true">{entry.code[index] ?? ''}</span>
      {/each}
    </div>
    {#if entry.problem}<p class="text-13 text-red-ink" id={errorId} role="alert">{entry.problem}</p>{/if}
  </div>

  <Button look="strong" type="submit" class="h-13 text-16" disabled={entry.code.length < CODE_DIGITS || entry.wait > 0} aria-busy={entry.busy}>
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
