<script lang="ts">
  import type { FormKind, FormQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  type Props = {
    /** Absent for a new one. */
    question?: FormQuestion
    onput: (question: FormQuestion) => void
    /** One place up or down. Absent for a new one. */
    onmove?: (step: -1 | 1) => void
    onclose: () => void
  }
  let { question, onput, onmove, onclose }: Props = $props()

  // svelte-ignore state_referenced_locally
  let label = $state(question?.label ?? '')
  // svelte-ignore state_referenced_locally
  let kind = $state<FormKind>(question?.kind ?? 'short')
  // svelte-ignore state_referenced_locally
  let needed = $state(question?.required ?? false)
  // svelte-ignore state_referenced_locally
  let written = $state(question?.options?.join('\n') ?? '')
  let refused = $state(false)

  const options = $derived(written.split('\n').map((one) => one.trim()).filter((one) => one !== ''))

  function submit() {
    refused = kind === 'choice' && (options.length < 2 || options.length > 8 || new Set(options).size < options.length || options.some((one) => one.length > 40))
    if (refused || label.trim() === '') return
    onput({ label: label.trim(), kind, required: needed, ...(kind === 'choice' && { options }) })
  }
</script>

{#snippet places()}
  <Button look="quiet" class="h-10 px-3" onclick={() => onmove?.(-1)}>{t.flows.up}</Button>
  <Button look="quiet" class="h-10 px-3" onclick={() => onmove?.(1)}>{t.flows.down}</Button>
{/snippet}

<Dialog title={question ? t.flowForm.changeQuestion : t.flowForm.newQuestion} submitLabel={t.form.save} width={420} {onclose} onsubmit={submit} aside={onmove ? places : undefined}>
  <div class="flex flex-col gap-4">
    <Field label={t.flowForm.question}>
      {#snippet children(field)}
        <input class="control h-12" data-autofocus required maxlength="100" bind:value={label} {...field} />
      {/snippet}
    </Field>
    <Field label={t.flowForm.answer}>
      {#snippet children(field)}
        <Select value={kind} onchoose={(chosen) => (kind = chosen as FormKind)} {...field}>
          {#each Object.entries(t.flowForm.kinds) as [value, name] (value)}<option {value}>{name}</option>{/each}
        </Select>
      {/snippet}
    </Field>
    {#if kind === 'choice'}
      <Field label={t.flowForm.options} error={refused ? t.flowForm.optionsRange : undefined}>
        {#snippet children(field)}
          <textarea class="control min-h-29 resize-none py-3" bind:value={written} {...field}></textarea>
        {/snippet}
      </Field>
    {/if}
    <SwitchLine name={t.flowForm.needed} get={() => needed} set={(on) => (needed = on)} />
  </div>
</Dialog>
