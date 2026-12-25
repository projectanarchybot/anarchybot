<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { monthSaid } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { PIN_ROOM, type Fact, type FactSubject } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { SUBJECTS } from './origin'

  type Props = {
    fact: Fact
    /** Only what is right and until when, where forgetting and the rest are not of this place. */
    brief?: boolean
    /** Characters the other pinned sentences already take. */
    taken?: number
    onforget?: (id: string) => void
    onclose: () => void
  }
  let { fact, brief = false, taken = 0, onforget, onclose }: Props = $props()

  const app = useApp()
  const saving = new Asking()

  // svelte-ignore state_referenced_locally
  let text = $state(fact.text)
  // svelte-ignore state_referenced_locally
  let subject = $state<FactSubject>(fact.subject)
  // svelte-ignore state_referenced_locally
  let until = $state(fact.until ?? '')
  // svelte-ignore state_referenced_locally
  let pinned = $state(fact.pinned)

  const room = $derived(Math.max(0, PIN_ROOM - taken - (pinned ? [...text.trim()].length : 0)))

  async function save() {
    const sentence = text.trim()
    const pin = () => app.ask({ type: 'pinFact', id: fact.id, pinned })
    const saved = await saving.run(async () => {
      // What is let go first makes room, and what is kept is measured as corrected.
      if (!pinned && fact.pinned) await pin()
      const corrected = sentence !== fact.text || subject !== fact.subject || until !== (fact.until ?? '')
      if (corrected) await app.ask({ type: 'correctFact', id: fact.id, text: sentence, subject, until })
      if (pinned && !fact.pinned) await pin()
    })
    if (saved) onclose()
  }
</script>

{#snippet forgetting()}
  <Button
    look="danger"
    class="h-10 px-4.5 max-mid:h-13"
    onclick={() => {
      onforget?.(fact.id)
      onclose()
    }}
  >
    {t.about.forget}
  </Button>
{/snippet}

{#snippet sentenceInput(attributes: Record<string, unknown>)}
  <input class="control h-12 max-mid:text-16" autocomplete="off" required maxlength="2000" data-autofocus {...attributes} bind:value={text} />
{/snippet}

<Dialog title={t.about.correct} submitLabel={t.form.save} busy={saving.busy} {onclose} onsubmit={() => void save()} aside={brief ? undefined : forgetting}>
  <!-- The ring of the first field is drawn outside it, where the dialog would cut it. -->
  <div class="flex flex-col gap-4 pt-0.5">
    {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
    {#if brief}
      <Field label={t.sources.whatIsRight}>
        {#snippet children(attributes)}{@render sentenceInput(attributes)}{/snippet}
      </Field>
    {:else}
      {@render sentenceInput({ 'aria-label': t.about.sentence })}
      <Field label={t.about.subject}>
        {#snippet children(attributes)}
          <Select value={subject} onchoose={(chosen) => (subject = chosen as FactSubject)} {...attributes}>
            {#each Object.keys(SUBJECTS) as one (one)}
              <option value={one}>{t.about.subjects[one as FactSubject]}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
    {/if}
    <Field label={t.about.until}>
      {#snippet children(attributes)}
        <input type="date" class="control h-12 max-mid:text-16" {...attributes} bind:value={until} />
      {/snippet}
    </Field>
    {#if !brief}<SwitchLine name={t.about.remember} help={t.about.room(room)} get={() => pinned} set={(on) => (pinned = on)} />{/if}
    {#if !brief && fact.former}
      <div class="flex items-center gap-3 rounded-[18px] bg-field px-4 py-3">
        <Icon name={more.history} class="text-muted" />
        <p class="flex min-w-0 flex-col">
          <span class="font-semibold [overflow-wrap:anywhere]">{t.about.was(fact.former.text)}</span>
          <span class="text-13 text-muted">{t.about.between(monthSaid(fact.former.since, Date.now()), monthSaid(fact.former.until, Date.now()))}</span>
        </p>
      </div>
    {/if}
  </div>
</Dialog>
