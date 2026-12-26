<script lang="ts" generics="K">
  // The frame of a page's panel (the owner, 2026-12-16, by question: "One frame, two panels"; Downloads, Requests,
  // Insights, Settings and Health each drew a copy of it before): opened from the page's index, beside it on a roomy
  // window, over it on a phone. Its bar: where it is (Crumbs: back, the page, its group, where it was opened from, this
  // list, view, part or problem, its siblings; with no place to say yet, Back and the page's name), the pill (the page's
  // search and Select, the list's own button; or the panel's own, as Insights' funnel or Settings' Reset) and a button of
  // the panel's own beside it (Settings' place); under it what it holds, scrolled, its place kept (lib/ui/keepsPlace).
  import type { Snippet } from 'svelte';
  import { backOne, upToPage } from '../core/panel.svelte';
  import Crumbs, { type Level, type Siblings } from '../ui/Crumbs.svelte';
  import { glass, handGlass, type PillSettings } from '../ui/glass.svelte';
  import { rowRoot } from '../ui/glassRow.svelte';
  import Icon from '../ui/Icon.svelte';
  import { keepsPlace } from '../ui/keepsPlace';
  import { slot } from '../ui/slots';
  import { everywhere } from './searchScope.svelte';
  const ContentControls = slot('ContentControls');
  const GlobalResults = slot('GlobalResults');

  let {
    page,
    name,
    here,
    group = null,
    step = null,
    siblings = null,
    pill: own = null,
    back = null,
    extra = null,
    flow = false,
    compact = false,
    beside = false,
    selectable = false,
    selecting = $bindable(),
    scroller = $bindable(),
    place,
    children,
  }: {
    /** The page whose panel it is: the trail's step up, and the search the pill carries. */
    page: 'downloads' | 'requests' | 'insights' | 'settings' | 'health';
    /** The page's name, in the trail. */
    name: string;
    /** Where one is: the list's, view's, part's or problem's own name; none yet (Health's problem while its report is
     *  read, or after the read failed): Back and the page's name alone, as its title. */
    here: string | null;
    /** Its group on the page, after the page in the trail: a picker of the page's groups (lib/ui/groupCrumb). */
    group?: Level | null;
    /** Where it was opened from (Insights' view; a thing's part in Settings), a step Back goes back to: the trail's last
     *  level, beside the page's index too. */
    step?: Level | null;
    /** Where one is, as a picker of its siblings (lib/ui/Crumbs): the page's other lists, its group's other views. */
    siblings?: Siblings | null;
    /** The panel's own pill (Insights': its funnel, its sliders, the Map's full screen; Settings': Reset, Basic or
     *  Advanced); else the page's search and Select. */
    pill?: (() => PillSettings | null) | null;
    /** A Back of its own (Settings' thing: back to its part, beside the page's index too); else one step back, none beside. */
    back?: (() => void) | null;
    /** A button of the panel's own beside the pill (Settings' place), in its bar and in the glass on a phone; else Select
     *  beside the page's list. */
    extra?: Snippet | null;
    /** What it holds lays itself out (Insights' views, Settings' parts): one plain column, not a list's spaced groups. */
    flow?: boolean;
    /** What it holds sits nearer together (Health's problem: how it stands, how much, its groups): 16 px apart, not a
     *  list's 24. */
    compact?: boolean;
    /** Beside the page's index on a roomy window: no page or group in the trail, no siblings, no Back but its own. */
    beside?: boolean;
    /** Whether the list has a row Select can tick. */
    selectable?: boolean;
    /** Select's ticked rows; null with Select off. */
    selecting?: Set<K> | null;
    /** Its scroll, for a panel that sets its place itself (Settings: a part or a thing's page starts at its top). */
    scroller?: HTMLElement;
    /** What its place keeps with the scroll (lib/ui/keepsPlace): the row open in it (Health's), opened again on back. */
    place?: Parameters<typeof keepsPlace>[0];
    /** The list or the view. */
    children: Snippet;
  } = $props();

  // On a phone this panel's glass is App's (lib/glass, the owner 2026-10-25: one glass, page's and panel's): handed over,
  // its own bar not drawn, its list or view under the glass.
  const handed = $derived(glass.one && !beside);
  // Back: the panel's own (Settings' thing: back to its part), else one step back; beside the page's index, none.
  const goBack = $derived(back ?? (beside ? null : backOne));
  // The top bar's glass, one rule on every page (plans.md 0.19): Select is the list's own button, in the pill's slot for
  // it, never a glass of its own beside the pill; beside the page's list on a roomy window, where this panel has no pill,
  // its bar's. A panel with a pill of its own (Insights', Settings') hands that instead.
  const pill = () => (own ? own() : !beside ? { filter: false, view: false, search: page, extra: selectButton } : null);
  handGlass(() => handed, { left: glassLeft, pill, extra: glassExtra });
</script>

<!-- This panel's glass: its own bar's parts, or App's on a phone (lib/glass). -->
{#snippet glassLeft()}
  {#if here === null}
    <!-- No place to say yet (Health's problem while its report is read, or after the read failed): Back, the page's name. -->
    {#if goBack}<span class="navpill glass-pill"><button class="glyph-button" aria-label="Back" title="Back" onclick={goBack}><Icon name="back" size={22} /></button></span>{/if}
    <h2 class="title">{name}</h2>
  {:else}
    <Crumbs
      back={goBack}
      trail={[...(beside ? [] : [{ label: name, go: () => upToPage(page) }, ...(group ? [group] : [])]), ...(step ? [step] : [])]}
      {here}
      siblings={beside ? null : siblings}
    />
  {/if}
{/snippet}
{#snippet selectButton()}
  {#if selectable}<button class="own glyph-button" aria-label="Select" title="Select" aria-pressed={!!selecting} onclick={() => (selecting = selecting ? null : new Set())}><Icon name="listChecks" size={22} /></button>{/if}
{/snippet}
{#snippet glassExtra()}
  {#if extra}{@render extra()}{:else if beside && selectable}<span class="navpill glass-pill">{@render selectButton()}</span>{/if}
{/snippet}

<div class="view" class:handed>
  {#if !handed}
    <div class="bar" {@attach rowRoot()} class:beside={beside && !back}>
      {@render glassLeft()}
      {#if extra}
        <!-- A button of the panel's own sits with the pill (Settings' place), nearer to it than the bar's parts are. -->
        <span class="end">{#if pill()}<ContentControls {...pill()!} />{/if}{@render extra()}</span>
      {:else}
        {#if pill()}<ContentControls {...pill()!} />{/if}
        {@render glassExtra()}
      {/if}
    </div>
  {/if}
  <div class="scroll" class:flow class:compact class:away={handed && everywhere()} bind:this={scroller} {@attach keepsPlace(place)}>
    {@render children()}
    <!-- On a phone, over the page: the global results at the end of this list (decision 0072). -->
    {#if handed && everywhere()}<GlobalResults />{/if}
  </div>
</div>

<style>
  /* Its bar on top, what it holds under it. */
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .bar {
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 65px;
    padding: 8px 8px 8px 12px;
    border-bottom: 1px solid var(--border);
  }

  /* Beside the list, with no Back: the name in line with what it holds under it. */
  .bar.beside {
    padding-left: clamp(12px, 2vw, 24px);
  }

  /* A button of the panel's own and the pill (Settings'): together, nearer than the bar's parts. */
  .end {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  /* With no place to say yet (Health's problem while its report is read): the page's name, as its title. */
  .title {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    font-size: 20px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .scroll {
    display: grid;
    flex: 1;
    align-content: start;
    gap: 24px;
    min-height: 0;
    overflow-y: auto;
    padding: 16px clamp(12px, 2vw, 24px) calc(var(--mini-h, 0px) + 16px);
  }

  /* What lays itself out (Insights' views, Settings' parts): one plain column, as their own panels drew it. */
  .scroll.flow {
    display: block;
  }

  /* Its pieces nearer together (Health's problem). */
  .scroll.compact {
    gap: 16px;
  }

  /* The bar's own buttons (the list's Select, in the pill or in its own glass beside the list; Back with no place to say
     yet) are glyph buttons on a glass pill (app.css); Select lit while one is choosing. */
  .own[aria-pressed='true'] {
    color: var(--accent);
  }

  /* Its glass handed to App's row on a phone (lib/glass): the list starts under it, its first heading where the page's
     is (the glass's room, then its own 16 px; it began 12 px higher, the owner 2026-10-25). */
  .view.handed .scroll {
    padding-top: calc(var(--bar-room, 0px) + var(--mini-top, 0px) + var(--glass-top) + 16px);
    padding-bottom: calc(var(--mini-h, 0px) + var(--glass-bottom) + 16px);
  }
</style>
