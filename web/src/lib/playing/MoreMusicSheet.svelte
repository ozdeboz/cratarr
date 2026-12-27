<script lang="ts" module>
  import { panSafe } from '../ui/panSafe';
  import { local, type AutoplayMode, type RadioBy } from './localPlayer.svelte';

  export const AUTOPLAY_NAMES: Record<AutoplayMode, string> = { similar: 'Similar', artist: 'Same artist', era: 'Same era', random: 'Random', taste: 'Your taste' };
  export const RADIO_NAMES: Record<RadioBy, string> = { track: 'Similar to the track', artist: 'Same artist', era: 'Same era' };

  /** What is on, part by part, each with its icon (the icon follows what is on, the owner said): the queue's pill. */
  export function moreMusicParts(): { icon: 'radio' | 'infinity' | 'repeat'; text: string }[] {
    const parts: { icon: 'radio' | 'infinity' | 'repeat'; text: string }[] = [];
    if (local.radio) parts.push({ icon: 'radio', text: local.radioBy === 'track' ? 'Radio' : `Radio, ${RADIO_NAMES[local.radioBy].toLowerCase()}` });
    if (local.repeat === 'all') parts.push({ icon: 'repeat', text: 'Repeat' });
    if (local.autoplay) parts.push({ icon: 'infinity', text: `${AUTOPLAY_NAMES[local.autoplay.mode]}${local.autoplay.albums ? ', albums' : ''}` });
    return parts;
  }

  /** What is on, in a line: the sheet's chip ("Radio · ∞ Similar", "Off"). */
  export function moreMusicLine() {
    const parts = [local.radio ? (local.radioBy === 'track' ? 'Radio' : `Radio, ${RADIO_NAMES[local.radioBy].toLowerCase()}`) : null, local.repeat === 'all' ? 'Repeat' : null, local.autoplay ? `∞ ${AUTOPLAY_NAMES[local.autoplay.mode]}${local.autoplay.albums ? ', albums' : ''}` : null];
    return parts.filter(Boolean).join(' · ') || 'Off';
  }
</script>

<script lang="ts">
  // More music (decision 0036, amended; one sheet for both, decided 2026-10-16): what plays besides what was chosen.
  // Radio, between: tracks like each of the queue's own tracks (similar to it, its artist or its era), so many after
  // it. Autoplay, at the end: what plays when the queue runs out, Repeat (the queue goes round, MORE-8) among them, then its
  // switches (whole albums while albums were playing), saying what it does while it is on (Restart playlists is gone, the owner 2026-10-24). Each a choice of one, as View's order (a round mark); the sheet stays
  // open while it is set. What depends on a choice shows only while that is on, beside it (the owner, 2026-10-24): how
  // many after each track in Radio's card, Autoplay's switch in its card, Ignore favourites while either plays. From
  // the queue's floating pill and the player's radio button.
  import Card from '../ui/Card.svelte';
  import ChoiceList from '../ui/ChoiceList.svelte';
  import SettingRow from '../lists/SettingRow.svelte';
  import Switch from '../ui/Switch.svelte';
  import MenuSheet from '../ui/MenuSheet.svelte';
  import SimilarBy from './SimilarBy.svelte';
  import { RADIO_BYS, RADIO_MAX, setAutoplay, setRadio, setRepeat, setSkipFavourites, sourcesChanged } from './localPlayer.svelte';
  import { playingLibraries } from './playingLibraries';
  import { libraryOn, mine, setMoreFrom, turnLibrary } from '../core/mySettings.svelte';
  import { serverMode } from '../core/serverMode.svelte';

  let { onclose }: { onclose: () => void } = $props();

  // A server's mode (decision 0098; the owner, 2026-11-03: "Its sheet offers only what that mix can do"): that server's
  // own mix, after each track or when the queue ends; no ways of choosing, no albums, favourites or libraries.
  const server = serverMode();
  const RADIO: { value: RadioBy | 'off'; label: string }[] = server
    ? [{ value: 'off', label: 'Off' }, { value: 'track', label: `${server.name}'s mix` }]
    : [{ value: 'off', label: 'Off' }, ...RADIO_BYS.map((by) => ({ value: by, label: RADIO_NAMES[by] }))];
  const radioNow = $derived<RadioBy | 'off'>(local.radio ? local.radioBy : 'off');
  // How many after each track: a slider (the owner), 1 to the player's most; the number follows the finger, and is set
  // when it lifts (each setting asks the server anew).
  let dragging = $state<number | null>(null);
  type AtTheEnd = AutoplayMode | 'stop' | 'repeat';
  const ENDS: { value: AtTheEnd; label: string }[] = [{ value: 'stop', label: 'Stop' }, { value: 'repeat', label: 'Repeat' }];
  const AUTOPLAY: { value: AtTheEnd; label: string }[] = server
    ? [...ENDS, { value: 'similar', label: `${server.name}'s mix` }]
    : [...ENDS, ...(Object.entries(AUTOPLAY_NAMES) as [AutoplayMode, string][]).map(([value, label]) => ({ value, label }))];
  const now = $derived<AtTheEnd>(local.repeat === 'all' ? 'repeat' : (local.autoplay?.mode ?? 'stop'));
  function atTheEnd(v: AtTheEnd) {
    if (v === 'repeat') return setRepeat('all');
    if (v === 'stop' && local.repeat === 'all') return setRepeat('off');
    setAutoplay(v);
  }
  const albums = $derived(local.autoplay?.albums ?? false);

  // From (the owner, 2026-10-25: the sources in the sheet too, "otherwise there will be no way to control that"): the
  // account's own, as Settings' Radio and Autoplay has them; every player reads them, so a change counts at once.
  if (playingLibraries().own() === null) playingLibraries().read().catch(() => {});
  const libraries = $derived(playingLibraries().own() ?? []);
  const changedThen = (p: Promise<void>) => p.then(sourcesChanged, () => {});
</script>

<MenuSheet label="More music" icon="radio" title="More music" chips={[moreMusicLine()]} {onclose}>
  <div class="parts">
    <Card title="Radio" note="after each of your tracks" label="Radio">
      <ChoiceList label="Radio" options={RADIO} value={radioNow} onchange={(v) => (v === 'off' ? setRadio(false) : setRadio(true, { by: v }))} />
      {#if radioNow === 'track' && !server}<SimilarBy />{/if}
      {#if local.radio}<div class="count">
        <SettingRow label="After each track">
          <input
            type="range" use:panSafe
            min="1"
            max={RADIO_MAX}
            step="1"
            value={dragging ?? local.radioCount}
            aria-label="Tracks after each track"
            oninput={(e) => (dragging = Number(e.currentTarget.value))}
            onchange={(e) => {
              setRadio(local.radio, { count: Number(e.currentTarget.value) });
              dragging = null;
            }}
          />
          <output>{dragging ?? local.radioCount}</output>
        </SettingRow>
      </div>{/if}
    </Card>
    <Card title="Autoplay" note="when the queue ends" label="Autoplay">
      <ChoiceList label="Autoplay" options={AUTOPLAY} value={now} onchange={atTheEnd} />
      {#if now === 'similar' && !server}<SimilarBy />{/if}
      {#if local.autoplay && !server}
        <div class="switches">
          <Switch
            label="Queue albums"
            hint="While albums play, whole albums instead of single tracks."
            hintWhenOn
            checked={albums}
            onchange={(on) => local.autoplay && setAutoplay(local.autoplay.mode, { albums: on })}
          />
        </div>
      {/if}
    </Card>
    {#if (local.radio || local.autoplay) && !server}
      <!-- For both (the owner): hearted tracks are left out of what Radio and Autoplay pick. -->
      <Switch
        card
        label="Ignore favourites"
        hint="Radio and Autoplay leave out your hearted tracks."
        hintWhenOn
        checked={local.skipFavourites}
        onchange={setSkipFavourites}
      />
      <Card title="From" note="where they find music" label="From">
        {#each libraries as l (l.id)}
          <Switch label={l.name} checked={libraryOn(l.id)} onchange={(on) => changedThen(turnLibrary(l.id, on, libraries.map((x) => x.id)))} />
        {/each}
        <Switch
          label="Bandcamp"
          hint="Discover's suggestions that play there, as previews."
          hintWhenOn
          checked={mine.moreFrom.bandcamp}
          onchange={(on) => changedThen(setMoreFrom({ bandcamp: on }))}
        />
      </Card>
    {/if}
  </div>
</MenuSheet>

<style>
  /* Its parts are cards (lib/ui/Card), each a choice of one (lib/ui/ChoiceList); the switches lib/ui/Switch's. */
  .parts {
    --card: color-mix(in srgb, var(--text) 6%, transparent);
    display: grid;
    gap: 8px;
    padding: 4px 16px 16px;
  }

  /* How many after each track, at Radio's foot (while Radio is on): a slider, its number after it. */
  .count {
    margin-top: 4px;
    border-top: 1px solid var(--border);
  }

  /* Autoplay's switches, at its card's foot (while it plays). */
  .switches {
    margin-top: 4px;
    border-top: 1px solid var(--border);
  }

  /* The sheet's one slider, as wide as the sheet (the owner's iPhone, 2026-10-27: a short one under its name). */
  .count :global(.control) {
    flex: 1 1 14em;
  }

  .count input {
    flex: 1;
    width: auto;
    min-width: 0;
    accent-color: var(--art-accent, var(--accent));
  }

  .count output {
    width: 2ch;
    margin-left: 8px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

</style>
