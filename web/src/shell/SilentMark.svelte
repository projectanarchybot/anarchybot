<script lang="ts">
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
</script>

<span class="relative flex flex-none text-muted">
  <span class="cut flex"><Icon name={more.bell} size={15} /></span>
  <span class="stroke" aria-hidden="true"></span>
  <span class="sr-only">{t.contacts.muted}</span>
</span>

<style>
  /* A gap along the diagonal, so the stroke reads over the bell on any background. */
  .cut {
    mask: linear-gradient(to bottom left, #000 calc(50% - 2.25px), #0000 0 calc(50% + 2.25px), #000 0);
  }

  .stroke {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 1.8px;
    height: 18px;
    border-radius: 1px;
    background: currentcolor;
    transform: translate(-50%, -50%) rotate(-45deg);
  }
</style>
