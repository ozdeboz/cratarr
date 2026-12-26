<script lang="ts">
  // An Insights view in the panel (the owner, 2026-10-24: Insights as Settings and Health): opened from the page's list,
  // beside it on a roomy window (no ✕ there), over it on a phone. Its bar: where it is (Collection › Overview) and the
  // pill the pages have (lib/shell/ContentControls: the same glass, the same motion; the owner, 2026-10-25): its funnel opening what is
  // counted, its sliders how it is shown (lib/listening/InsightsSheet), each where the view has any. The views are the tabs' as they
  // were (Collection's sections, Listening's History and Profile, the Map). Its bar, its glass on a phone and its scroll are
  // the pages' panels' one frame (lib/lists/PanelFrame).
  import InsightsCollection from './InsightsCollection.svelte';
  import DiscoveryList from './DiscoveryList.svelte';
  import InsightsListening from './InsightsListening.svelte';
  import InsightsMap from './InsightsMap.svelte';
  import InsightsProfile from './InsightsProfile.svelte';
  import InsightsSheet from './InsightsSheet.svelte';
  import { insightsFilter, insightsView } from './insightsControls.svelte';
  import { INSIGHTS_VIEWS, showView, type InsightsView } from './insightsViews';
  import { insights, mapFull } from './insights.svelte';
  import Notice from '../ui/Notice.svelte';
  import PageLoading from '../ui/PageLoading.svelte';
  import { backOne, INSIGHTS, isStep, viewSibling } from '../core/panel.svelte';
  import type { Level, Siblings } from '../ui/Crumbs.svelte';
  import { groupsOf, landingOf, remembered } from '../ui/groupCrumb';
  import { prefs } from '../core/prefs.svelte';
  import PanelFrame from '../lists/PanelFrame.svelte';
  import { matchesSearch, pageView, searchElsewhere } from '../lists/pageView.svelte';
  import Group from '../ui/Group.svelte';
  import Item from '../ui/Item.svelte';

  let { view, beside = false }: { view: InsightsView; beside?: boolean } = $props();

  // The page's search through every view (the owner, 2026-11-02, as Settings' parts): under this view, the other
  // views the words name; a tap opens one, the words still searched.
  const otherViews = $derived(pageView.query.trim() ? INSIGHTS_VIEWS.filter((x) => x.id !== view && !x.under && matchesSearch(x.label, x.group)) : []);
  searchElsewhere(() => otherViews.length > 0);
  // The views and their controls read the tab and its section: set before they draw.
  $effect.pre(() => showView(view));
  $effect(() => insights.load());
  const v = $derived(INSIGHTS_VIEWS.find((x) => x.id === view) ?? INSIGHTS_VIEWS[0]);
  const filters = $derived(insightsFilter());
  const views = $derived(insightsView());
  // The funnel is lit while it leaves something out: a library or a source switched off.
  const leftOut = $derived(filters.some((g) => g.controls.some((c) => c.kind === 'toggle' && !c.get())));
  let sheet = $state<'filter' | 'view' | null>(null);
  const pill = () =>
    filters.length || views.length || !beside || view === 'map'
      ? {
          filter: filters.length > 0,
          view: views.length > 0,
          filterLit: leftOut,
          onfilter: () => (sheet = 'filter'),
          onview: () => (sheet = 'view'),
          search: beside ? null : 'insights',
          // The Map alone has a full screen (the owner, 2026-10-27).
          action: view === 'map' ? { icon: 'fullscreen' as const, label: 'Full screen', run: () => (mapFull.on = true) } : null,
        }
      : null;

  // Its group as a level above, a picker of the groups (lib/ui/Crumbs, lib/ui/groupCrumb; the owner, 2026-11-02: one picker of
  // every view was "way too tall"), landing on the view last seen in one, else its first; the view's own name a picker
  // of its group's other views. A view under another is seen as that one.
  const parts = INSIGHTS_VIEWS.filter((x) => !x.under).map((x) => ({ id: x.id as string, group: x.group as string, label: x.label }));
  const groupLevel = $derived<Level>({
    label: v.group,
    pick: {
      menuLabel: 'Insights groups',
      options: groupsOf(parts).map((g) => ({ id: g, label: g })),
      chosen: v.group,
      onchoose: (g) => {
        const to = g === v.group ? null : landingOf(parts, g, prefs.groupLast[`insights/${g}`]);
        if (to) viewSibling(INSIGHTS + to);
      },
    },
  });
  const siblings = $derived.by<Siblings | null>(() => {
    const own = parts.filter((x) => x.group === v.group);
    return beside || v.under || own.length < 2 ? null : { menuLabel: `${v.group} shows`, options: own.map((x) => ({ id: x.id, label: x.label })), chosen: v.id, onchoose: (id) => viewSibling(INSIGHTS + id) };
  });
  // The view a deeper one was opened from (a step: Back goes back to it), the trail's last level; beside the list too.
  const step = (): Level | null => (v.under && isStep() ? { label: INSIGHTS_VIEWS.find((x) => x.id === v.under)?.label ?? v.group, go: backOne } : null);
  $effect(() => {
    prefs.groupLast = remembered(prefs.groupLast, 'insights', v.group, v.under ?? v.id);
  });
</script>

<!-- The levels Back walks through (lib/ui/Crumbs): Insights, the view a deeper one was opened from; between them its
     group, a heading of the page's list and not a place: a picker of the groups (the owner, 2026-11-02). On a phone
     the view's name picks another view of its group. Its bar, its glass on a phone and its scroll: the panels' one frame
     (lib/lists/PanelFrame), the view laying itself out. -->
<PanelFrame page="insights" name="Insights" here={v.label} group={groupLevel} step={step()} {siblings} {pill} flow {beside}>
  {#if view === 'discover-missing' || view === 'discover-excluded'}
    <DiscoveryList kind={view === 'discover-missing' ? 'missing' : 'excluded'} />
  {:else if view === 'history'}
    <InsightsListening />
  {:else if view === 'profile'}
    <InsightsProfile />
  {:else if view === 'map'}
    <InsightsMap />
  {:else if insights.error}
    <Notice text={insights.error} away="Insights need Cratarr." />
  {:else if !insights.data}
    <PageLoading />
  {:else}
    <InsightsCollection data={insights.data} />
  {/if}
  {#if otherViews.length}
    <!-- The other views the search names (lib/ui/Group, Item). -->
    <Group title="Other views">
      {#each otherViews as o (o.id)}<Item name={o.label} line={o.group} onclick={() => viewSibling(INSIGHTS + o.id)} />{/each}
    </Group>
  {/if}
</PanelFrame>

{#if sheet}<InsightsSheet title={`${v.group} › ${v.label}`} part={sheet} onclose={() => (sheet = null)} />{/if}

