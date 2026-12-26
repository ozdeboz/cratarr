// The Library's album cards' least widths, per layout and size step (the owner, 2026-12-16, by question: "Each with its
// page": each list's widths its own card design). The shelf and the composers' list size their grid by them; the Library's
// pages hand them to the View sheet's Size (lib/lists/pageView usePageWidths).
import type { AlbumLayout } from '../core/prefs.svelte';

/** An album's least width per size step (prefs.albumZoom): rows need room for their lines, covers less. A table has one
 *  album a line, and no size steps (decision 0042). */
export const ALBUM_WIDTHS: Record<AlbumLayout, readonly number[]> = {
  rows: [240, 280, 340, 420, 520, 680],
  grid: [110, 140, 170, 210, 260, 340],
  table: [],
  // Flow sizes itself from the room it has (lib/home/CoverFlow).
  flow: [],
};
