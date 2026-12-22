<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'checked' | 'type'> & { checked: boolean }
  let { checked = $bindable(), ...rest }: Props = $props()
</script>

<input type="checkbox" role="switch" class="finger" bind:checked {...rest} />

<style>
  input {
    position: relative;
    flex: none;
    appearance: none;
    width: 44px;
    height: 26px;
    border-radius: 13px;
    background: var(--outline);
    cursor: pointer;
  }

  input::before {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: #fff;
    content: '';
    transition: transform 150ms ease-out;
  }

  input:checked {
    background: var(--blue);
  }

  input:checked::before {
    transform: translateX(18px);
  }
</style>
