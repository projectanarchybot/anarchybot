<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { actionFor, comboOf, DEFAULT_KEYS, type KeyAction } from '../lib/way'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { capsOf, FIXED, keyLabel, refusalOf } from './keymap'

  const app = useApp()
  const titleId = $props.id()

  const changed = $derived(app.order.way?.keys ?? {})
  const actions = Object.keys(DEFAULT_KEYS) as KeyAction[]
  /** The one whose new key is waited for. */
  let pressing = $state<KeyAction>()
  let said = $state('')

  const close = () => (app.keysShown = false)

  function set(action: KeyAction, combo: string | null) {
    pressing = undefined
    said = ''
    app.ask({ type: 'way', set: { keys: { [action]: combo } } }).catch(() => (said = t.way.notKept))
  }

  function pressed(event: KeyboardEvent) {
    // Alone, Shift and the like are the start of a combination.
    if (!pressing || ['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'Dead'].includes(event.key)) return
    // Nothing else reads a key that is being given: not the page, and not this dialog, which Escape would close.
    event.preventDefault()
    event.stopPropagation()
    const action = pressing
    if (event.key === 'Escape') return void (pressing = undefined)
    if (event.key === 'Delete') return set(action, null)
    const combo = event.key === '?' ? '?' : comboOf(event)
    const refusal = refusalOf(action, combo, changed)
    if (!refusal) return set(action, actionFor(event) === action ? null : combo)
    said = refusal.why === 'clash' ? t.keys.clash(t.keys.names[refusal.with]) : t.keys[refusal.why]
  }
</script>

{#snippet row(name: string, caps: readonly string[])}
  <span class="min-w-0 flex-1">{name}</span>
  <span class="flex flex-none gap-1.5">
    {#each caps as cap, at (at)}<kbd class="flex h-8 min-w-8 items-center justify-center rounded-[10px] bg-field px-2.5 font-sans text-13 font-semibold inset-ring inset-ring-line">{cap}</kbd>{/each}
  </span>
{/snippet}

<Modal labelledby={titleId} onclose={close} width={420}>
  <DialogHeader title={t.keys.title} id={titleId} onclose={close} />
  <!-- svelte-ignore a11y_no_static_element_interactions (keys pressed on the buttons inside) -->
  <div class="flex min-h-0 flex-col overflow-y-auto px-6 pb-6 max-mid:px-5" onkeydown={pressed}>
    <p class={['pb-2 text-13', said ? 'text-red-ink' : 'text-muted', !pressing && !said && 'sr-only']} role="status">{said || (pressing ? t.keys.press : '')}</p>
    <ul class="flex flex-col gap-1.5">
      {#each actions as action (action)}
        <li class="flex min-h-12 flex-none items-center gap-1.5">
          {@render row(t.keys.names[action], pressing === action ? ['…'] : capsOf(changed[action] ?? DEFAULT_KEYS[action]))}
          <IconButton
            icon="pencil"
            label={t.keys.change(t.keys.names[action])}
            size={44}
            iconSize={16}
            look={pressing === action ? 'marked' : 'bare'}
            pressed={pressing === action}
            onclick={() => {
              said = ''
              pressing = pressing === action ? undefined : action
            }}
          />
        </li>
      {/each}
      {#each FIXED as one (one.name)}
        <li class="flex min-h-12 flex-none items-center gap-1.5 pr-12.5">{@render row(t.keys.names[one.name], one.keys.map(keyLabel))}</li>
      {/each}
    </ul>
  </div>
</Modal>
