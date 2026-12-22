<script lang="ts">
  import { t } from '../lib/page-texts'
  import Segmented from '../ui/Segmented.svelte'
  import { type Talk, TALK_NAMES } from './talk'

  /** How a bot writes, in three ways anyone can tell apart. */
  type Props = { talk: Talk }
  let { talk = $bindable() }: Props = $props()
</script>

<Segmented label={t.form.talk} fill options={TALK_NAMES.map((value) => ({ value, label: t.form.talkNames[value] }))} bind:value={talk} />
