<script lang="ts">
  // Content (the owner, 2026-10-25: Home's part and Display's music profiles together). Home (the owner, 2026-10-24):
  // its sections in the user's order, each switched on or off (lib/ui/OrderList,
  // as the player's details and the profile's rows); and its header: a personal greeting in place of the moment's name,
  // and a picture of one's own in place of the weather's sky, kept on this device (lib/localCovers). Acts at once.
  import OrderReset from '../ui/OrderReset.svelte';
  import { CRATE_PART, FLOW_PARTS, HOME_PARTS, homeDefault, PROFILE_ROWS, prefs, type HomePart } from '../core/prefs.svelte';
  import { crates, loadCrates } from '../crates/crates.svelte';
  import { toast } from '../core/toast.svelte';
  import Group from '../ui/Group.svelte';
  import Item from '../ui/Item.svelte';
  import OrderList from '../ui/OrderList.svelte';
  import { localMode } from '../core/deviceMusic.svelte';
  import { serverMode } from '../core/serverMode.svelte';
  import { HOME_LIST_NAMES, HOME_LISTS, type HomeList } from '../core/servers/server';

  // A server's mode (decision 0098; the owner, 2026-11-03: Home per mode): its Home is that server's rows, switched on
  // and ordered here for it alone.
  const server = $derived(serverMode());
  const serverItems = HOME_LISTS.map((id) => ({ id, label: HOME_LIST_NAMES[id] }));
  import { LOCAL_PARTS } from '../home/localHome.svelte';
  import { offerReset } from '../core/reset.svelte';
  import { contentItems, HOME, PROFILES } from './resetItems.svelte';

  // What Reset puts back: the part's declaration (lib/settings/resetItems), each section's Reset its own of it.
  offerReset('content', contentItems);

  /** The first section leads Home as the flow on top, so only one made of albums may be first (the owner, 2026-10-24):
   *  another dragged there lands under the first that can lead; the last that can lead stays switched on. */
  function setParts(parts: HomePart[]) {
    const at = parts.findIndex((p) => FLOW_PARTS.includes(p));
    if (at < 0) {
      toast.show({ text: 'One album section stays on top', tone: 'error' });
      return;
    }
    prefs.homeParts = at === 0 ? parts : [parts[at], ...parts.slice(0, at), ...parts.slice(at + 1)];
  }

  // Your crates on Home (0.9.3; the owner, 2026-10-25): on, each of one's own crates joins the sections below (switched
  // on, at the end), to be ordered and switched as every section is; off, they leave Home and the list.
  $effect(() => {
    if (prefs.homeCrates && !crates.list) void loadCrates();
  });
  const ownCrates = $derived((crates.list ?? []).filter((c) => !c.permanent));
  const partOf = (id: string) => `${CRATE_PART}${id}` as HomePart;
  const items = $derived(prefs.homeCrates ? [...HOME_PARTS, ...ownCrates.map((c) => ({ id: partOf(c.id), label: c.name }))] : HOME_PARTS);
  const onParts = $derived(prefs.homeParts.filter((p) => !p.startsWith(CRATE_PART) || (prefs.homeCrates && ownCrates.some((c) => p === partOf(c.id)))));
  async function setHomeCrates(on: boolean) {
    prefs.homeCrates = on;
    const kept = prefs.homeParts.filter((p) => !p.startsWith(CRATE_PART));
    if (!on) {
      prefs.homeParts = kept;
      return;
    }
    if (!crates.list) await loadCrates();
    prefs.homeParts = [...kept, ...ownCrates.map((c) => partOf(c.id))];
  }
</script>

{#if server}
  {@const s = server}
  <Group title="Home" more={`In ${s.name}'s mode, Home is its own lists.`}>
    <OrderList items={serverItems} on={prefs.serverHome[s.id] ?? HOME_LISTS} label="Home's rows" onchange={(on: HomeList[]) => (prefs.serverHome[s.id] = on)} />
  </Group>
{:else}
<Group title="Home" more="The first is the flow at the top, so it is one made of albums: Music for the moment, New for you, Blast from the past, Grave digging or Favourite albums.">
  {#snippet tail()}
    <OrderReset items={contentItems} section={HOME} label="Home" />
  {/snippet}
  <Item name="Your crates on Home" toggle={{ checked: prefs.homeCrates, onchange: (on) => void setHomeCrates(on) }} />
  <OrderList
    {items}
    on={onParts}
    label="Home's sections"
    onchange={setParts}
    lead={{ may: (id) => FLOW_PARTS.includes(id), label: 'Can be featured on top' }}
    unavailable={localMode() ? { has: (id) => !LOCAL_PARTS.includes(id), note: 'Needs your server' } : null}
  />
</Group>

{/if}

<Group title="Music profiles">
  {#snippet tail()}
    {#if prefs.profile}<OrderReset items={contentItems} section={PROFILES} />{/if}
  {/snippet}
  <Item
    name="Shown"
    more={"A playlist's, a crate's or an artist's music at a glance, at the top of its page: its tempo, energy and danceability, its era, its styles, and its moods against your whole library.\n\nMost of it comes from AudioMuse, which listens to every track in Cratarr's library: tracks it has not heard yet count only by their tags (Health shows how far it is).\n\nBelow, choose which rows a profile shows and in what order; the rows above the line stay when one is folded."}
    toggle={{ checked: prefs.profile, onchange: (on) => (prefs.profile = on) }}
  />
  <!-- The rows in their order, the fold line among them: above it stays when a profile is folded. -->
  {#if prefs.profile}<OrderList
    items={PROFILE_ROWS}
    on={prefs.profileRows}
    label="The profile's rows"
    onchange={(v) => (prefs.profileRows = v)}
    fold={{ at: Math.min(prefs.profileFoldAt, prefs.profileRows.length), onchange: (at) => (prefs.profileFoldAt = at) }}
  />{/if}
</Group>
