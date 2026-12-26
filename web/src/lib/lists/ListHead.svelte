<script lang="ts" generics="K">
  // A list's header (Symfonium's, decided 2026-10-15): its order (a tap on it chooses the field in a sheet, the arrow
  // turns it round), how many, and the select icon when the list has a select mode. The panel's track lists and every
  // page's list have it, and only it sets the order and direction (decision 0060). A field counted by use (Plays, Last
  // played, …) starts most first when chosen.
  import Icon from '../ui/Icon.svelte';
  import ChoiceSheet from '../ui/ChoiceSheet.svelte';

  let {
    fields,
    value = $bindable(),
    down = $bindable(false),
    count,
    selecting = null,
    onselect,
    open = $bindable(false),
    countOnly = false,
    oncount = null,
    countLabel = '',
  }: {
    /** `most`: chosen, it starts most first (lib/pageView OrderField). */
    fields: readonly { value: K; label: string; most?: true }[];
    value: K;
    /** Turned round: descending. */
    down?: boolean;
    /** How many, in words ("12 tracks"). */
    count: string;
    /** Select mode on or off; null when the list has none. */
    selecting?: boolean | null;
    onselect?: () => void;
    /** The order's sheet is open (a view closing on Esc leaves it be meanwhile). */
    open?: boolean;
    /** How many alone, no order or select (a Library list as Flow, the owner 2026-10-26). */
    countOnly?: boolean;
    /** A tap on how many: what it counts turned to the other (a crate's records and tracks: the owner, 2026-11-02). */
    oncount?: (() => void) | null;
    /** That tap's name ("Show as tracks"). */
    countLabel?: string;
  } = $props();

  const label = $derived(fields.find((f) => f.value === value)?.label ?? fields[0]?.label ?? '');
</script>

<div class="listhead">
  {#if !countOnly}
    <button class="sortby" onclick={() => (open = true)}>{label}</button>
    <button class="icon" aria-label={down ? 'Descending' : 'Ascending'} title={down ? 'Descending' : 'Ascending'} onclick={() => (down = !down)}
      ><Icon name={down ? 'arrowDown' : 'arrowUp'} size={20} /></button
    >
  {/if}
  <span class="grow"></span>
  {#if oncount}<button class="count" aria-label={countLabel} title={countLabel} onclick={oncount}>{count}</button>{:else}<span class="count">{count}</span>{/if}
  {#if selecting !== null && !countOnly}
    <button class="icon" class:on={selecting} aria-pressed={selecting} aria-label="Start multi-select" title="Start multi-select" onclick={onselect}
      ><Icon name="listChecks" size={22} /></button
    >
  {/if}
</div>
{#if open}
  <!-- One of many: the one row with its round mark at the end (lib/ui/ChoiceList), closing on a choice. -->
  <ChoiceSheet
    title="Order"
    options={fields.map((f, i) => ({ value: String(i), label: f.label }))}
    value={String(fields.findIndex((f) => f.value === value))}
    onchange={(i) => {
      const f = fields[Number(i)];
      if (!f) return;
      if (f.value !== value) down = !!f.most;
      value = f.value;
    }}
    onclose={() => (open = false)}
  />
{/if}

<style>
  .listhead {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px 8px 4px 16px;
    color: var(--muted);
    font-size: 15px;
  }

  .sortby {
    padding: 8px 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    color: inherit;
    cursor: pointer;
  }

  .icon.on {
    color: var(--art-accent, var(--accent));
  }

  .grow {
    flex: 1;
  }

  .count {
    padding-right: 4px;
  }

  button.count {
    padding: 8px 4px 8px 8px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
</style>
