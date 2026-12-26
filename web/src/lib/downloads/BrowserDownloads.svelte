<script lang="ts">
  // Downloads in the installed page (0.9.8, lib/offline): what this browser holds, album by album, each its cover, its
  // name, how many tracks and how much, in the order kept (newest first). A tap plays it (from this browser, no server
  // needed); its trash takes it out. Settings › Sync says the quality and the total. Its covers and what the pill's
  // search reads come from the shelf (lib/shelfStore; decision 0085, step 2), so it all works with no network.
  import { albumCoverUrl } from '../listening/calls';
  import Cover from '../ui/Cover.svelte';
  import Icon from '../ui/Icon.svelte';
  import { plural } from '../listening/insights.svelte';
  import { playQueue } from '../playing/localPlayer.svelte';
  import { forgetOffline, offline, startOfflineAgain, type KeptTrack } from '../core/offline.svelte';
  import ConfirmSheet from '../ui/ConfirmSheet.svelte';
  import Group from '../ui/Group.svelte';
  import Item from '../ui/Item.svelte';
  import { toast } from '../core/toast.svelte';
  import Row from '../lists/Row.svelte';
  import { downloadedSize } from '../settings/editor.svelte';
  import { matchesSearch, searchNone } from '../lists/pageView.svelte';
  import { shelf, shelfCover } from './shelfStore.svelte';

  type Group = { key: string; title: string; artist: string | null; source: string; album: string | null; tracks: KeptTrack[]; bytes: number; at: number };
  const groups = $derived.by(() => {
    const by = new Map<string, Group>();
    for (const t of Object.values(offline.kept)) {
      const key = `${t.source}/${t.album_id ?? t.id}`;
      const g = by.get(key) ?? { key, title: t.album ?? t.name, artist: t.artist, source: t.source, album: t.album_id, tracks: [], bytes: 0, at: 0 };
      g.tracks.push(t);
      g.bytes += t.bytes;
      g.at = Math.max(g.at, t.at);
      by.set(key, g);
    }
    return [...by.values()].sort((a, b) => b.at - a.at);
  });
  /** What the shelf keeps of a group's tracks here. */
  const shelvedOf = (g: Group) => g.tracks.map((t) => shelf.tracks[`browser:${t.source}/${t.id}`]).filter((r) => !!r);
  const shown = $derived(
    groups.filter((g) => {
      const s = shelvedOf(g);
      const year = s.find((r) => r.year)?.year;
      return matchesSearch(g.title, g.artist, year ? String(year) : null, [...new Set(s.flatMap((r) => r.genres))].join(' '), g.tracks.map((t) => t.name).join(' '));
    }),
  );
  // The page's words leaving none of it (decision 0095): the pill says so from the magnifier.
  searchNone(() => !shown.length && { n: groups.length, one: 'download' });
  /** The kept list that cannot be read: starting it again is asked first. */
  let startingAgain = $state(false);
  const play = (g: Group) => playQueue(g.tracks.map(({ source, id, name, artist, album, album_id, duration_secs }) => ({ source, id, name, artist, album, album_id, duration_secs })), 0, g.title);
</script>

{#if offline.unreadable}
  <!-- The kept list that cannot be read (the owner, 2026-11-07): said, with its way out, as the app's. -->
  <Group><Item lead="bad" name="Kept list can't be read"><button class="retry" onclick={() => (startingAgain = true)}>Start again</button></Item></Group>
  {#if startingAgain}
    <ConfirmSheet
      title="Start the kept list again?"
      text="Downloads stay."
      label="Start again"
      icon="reset"
      danger={false}
      onconfirm={() => {
        startingAgain = false;
        startOfflineAgain().catch((e) => toast.fail(e, "The kept list couldn't start again"));
      }}
      onclose={() => (startingAgain = false)}
    />
  {/if}
{:else if !groups.length}
  <p class="empty">Nothing kept in this browser yet. Download…, in an album's or a playlist's menu, keeps it here.</p>
{:else}
  <ul>
    {#each shown as g (g.key)}
      <li>
        <Row size="large" title={g.title} sub={[g.artist, plural(g.tracks.length, 'track'), downloadedSize(g.bytes)].filter(Boolean).join(' · ')} label={`Play ${g.title}`} onclick={() => play(g)}>
          {#snippet front()}<span class="cover"><Cover src={shelfCover(g.source, g.album) ?? (g.album ? albumCoverUrl(g.source, g.album) : null)} /></span>{/snippet}
          {#snippet action()}<button class="icon" aria-label={`Remove ${g.title} from this browser`} title="Remove from this browser" onclick={() => void forgetOffline(g.tracks)}
              ><Icon name="trash" size={22} /></button
            >{/snippet}
        </Row>
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .cover {
    display: block;
    width: 48px;
    height: 48px;
    overflow: hidden;
    border-radius: 4px;
  }

  .retry {
    flex: none;
    padding: 8px 14px;
    border: 0;
    border-radius: 999px;
    background: color-mix(in srgb, var(--danger) 16%, transparent);
    color: var(--danger-ink);
    font: inherit;
    font-size: 14px;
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
    color: var(--muted);
    cursor: pointer;
  }

  .empty {
    margin-top: 32px;
    text-align: center;
    color: var(--muted);
  }
</style>
