<script lang="ts" module>
  import type { ListOrder } from '../ui/slots';

  const CRATE_VIEWS = [
    { value: 'records' as const, label: 'Records' },
    { value: 'tracks' as const, label: 'Tracks' },
  ];
</script>

<script lang="ts">
  // The page's View (lib/shell/ContentControls's view button, decided 2026-10-15): how its list shows: for playlists chips or a table
  // and the size, for albums rows, covers or a table and the size, a track list's columns. Not its order or direction,
  // which only its list's header sets (decision 0060).
  import type { Snippet } from 'svelte';
  import ColumnOrder from './ColumnOrder.svelte';
  import { COLUMNS, fit } from './columns.svelte';
  import MenuSheet from '../ui/MenuSheet.svelte';
  import { DATES, pageView } from './pageView.svelte';
  import { libraryLayout, libraryLayouts, libraryLayoutShown, playlistLayout, playlistLayouts, playlistLayoutShown, type LibraryList } from './layouts';
  import { prefs } from '../core/prefs.svelte';
  import Seg from '../ui/Seg.svelte';
  import SettingRow from './SettingRow.svelte';
  import SizeControl from './SizeControl.svelte';
  import { chooseMode, modeChosen, type ModeWhere } from '../core/basic.svelte';

  // `order`: the panel list's own order instead of a page's (`page` null). The Library's columns are its list's (`kind`, a list
  // of the device's, lib/lists/layouts): its records', or Classical's composers while they show, as its caller knows
  // (lib/library/classical). `editor`: the record's card placed by hand at Advanced, its caller's (lib/library/CardEditor).
  let {
    page = null,
    order = null,
    kind = 'albums',
    editor,
    onclose,
  }: { page?: string | null; order?: ListOrder | null; kind?: LibraryList; editor?: Snippet<['rows' | 'grid']>; onclose: () => void } = $props();
  const offered = $derived(COLUMNS[kind].map((c) => c.id));
  const layoutNow = $derived(libraryLayoutShown(kind));
  // Its Basic or Advanced: Settings' page's where it serves a page, the panel's where it serves the panel's list.
  const where = $derived<ModeWhere>(page ? 'page' : 'panel');
</script>

<!-- Basic and Advanced: as Settings shows it on the page, or in the panel (the owner, 2026-12-07; each this device's, 2026-12-08),
     through its one writer (lib/settings/basic's chooseMode, the pill's mode). -->
<MenuSheet
  label="View"
  icon="sliders"
  title="View"
  {onclose}
  end={{ icon: 'advanced', label: 'Advanced', on: modeChosen(where) === 'advanced', onclick: () => chooseMode(where, modeChosen(where) === 'advanced' ? 'basic' : 'advanced') }}
>
  <div class="parts">
    {#if order}
      {#if order.view}
        {@const v = order.view}
        <SettingRow card label="Show"><Seg label="Show" options={CRATE_VIEWS} bind:value={() => v.value, (x) => v.set(x)} /></SettingRow>
      {/if}
      {#if order.columns?.shown.length && order.view?.value !== 'records'}<ColumnOrder {...order.columns} />{/if}
    {:else if page === 'playlists'}
      <SettingRow card label="Layout"><Seg label="Layout" options={playlistLayouts()} bind:value={playlistLayout, (v) => (prefs.playlistLayout = v)} /></SettingRow>
      <!-- The table's columns wherever the table shows: chosen, or while the page's search has words (lib/lists/layouts). -->
      {#if playlistLayoutShown() === 'table'}
        <ColumnOrder kind="playlists" shown={fit('playlists', pageView.width).map((c) => c.id)} offered={COLUMNS.playlists.map((c) => c.id)} />
      {:else}
        <SettingRow card label="Size"><SizeControl widths={pageView.widths?.() ?? []} width={pageView.width} bind:value={prefs.zoom} /></SettingRow>
      {/if}
    {:else}
      {@render albums()}
    {/if}
  </div>
</MenuSheet>

{#snippet albums()}
  <SettingRow card label="Layout"><Seg label="Layout" options={libraryLayouts(kind)} bind:value={() => libraryLayout(kind), (v) => (prefs.albumLayout = v)} /></SettingRow>
  {#if layoutNow === 'table'}
    <!-- A table has no sizes; its columns, as many as the page has room for, in the order dragged here (decision 0042). -->
    <ColumnOrder {kind} shown={fit(kind, pageView.width, (id) => offered.includes(id)).map((c) => c.id)} {offered} />
  {:else}
    <SettingRow card label="Size"><SizeControl widths={pageView.widths?.() ?? []} width={pageView.width} bind:value={prefs.albumZoom} /></SettingRow>
  {/if}
  <!-- Composers have no dates. -->
  {#if kind !== 'composers'}<SettingRow card label="Dates"><Seg label="Dates" options={DATES} bind:value={prefs.relativeDates} /></SettingRow>{/if}
  <!-- At Advanced, the record's card placed by hand (APP-2, lib/library/CardEditor, the caller's `editor`): the row's or the tile's,
       the one shown. -->
  {#if kind === 'albums'}
    {#if modeChosen(where) === 'advanced' && (layoutNow === 'rows' || layoutNow === 'grid')}
      {@render editor?.(layoutNow)}
    {/if}
  {/if}
{/snippet}

<style>
  /* Each setting a row on a card of its own (lib/lists/SettingRow, lib/ui/Card). */
  .parts {
    display: grid;
    gap: 4px;
    padding: 4px 16px 16px;
  }
</style>
