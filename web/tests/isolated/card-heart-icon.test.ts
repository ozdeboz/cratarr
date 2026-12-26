// The card's heart (0.19.6; the owner, by question, 2026-12-14): a text "♥" so far, thin beside the icons, it becomes the icon set's
// heart. On the cover it is drawn as the Play button is (lib/CoverPlay): a green circle, the accent's, with a dark heart; it stays a
// mark, on favourites only, not a button. In the rows it is the same icon filled in the accent colour at the text's size, no
// circle. Where on the cover it sits is not this test's (the order of the cover's chips, #9). Read from the sources (no layout
// here), as the card layout's tests read them. Red first.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { libText as source } from '../harness/lib.ts';
import { style, pageStyle, drawn, rule, value, part } from '../harness/componentSource.ts';

test("in the rows the heart is the icon set's heart, filled in the accent colour at the text's size, with no circle", () => {
  const chip = source('library/CardChip.svelte');
  const heart = part(chip, "{:else if id === 'heart'}", '{:else if');
  assert.doesNotMatch(heart, /♥/, 'no text character');
  assert.match(heart, /\{#if isFavorite\(source, a\.id\)\}\{sep\}<span class="heart" role="img" aria-label="Favourite"><Icon name="heart" [^>]*\/><\/span>\{\/if\}/, 'favourites only');
  assert.match(chip, /import Icon from '\.\.\/ui\/Icon\.svelte';/);
  const css = style('library/CardChip.svelte');
  const box = rule(css, '.heart');
  assert.equal(value(box, 'color'), 'var(--accent-ink)');
  assert.equal(value(box, 'background'), null, 'no circle');
  assert.equal(value(box, 'border-radius'), null, 'no circle');
  const svg = rule(css, '.heart :global(svg)');
  assert.equal(value(svg, 'fill'), 'currentColor', 'filled');
  assert.equal(value(svg, 'width'), '1em', "the text's size");
  assert.equal(value(svg, 'height'), '1em', "the text's size");
});

test('on the cover it is drawn as Play is: the accent circle with a dark heart, its size and shadow; a mark on favourites only', () => {
  const shelf = source('library/AlbumShelf.svelte');
  const chips = part(shelf, '{#snippet coverChips(', '{/snippet}');
  assert.doesNotMatch(chips, /♥/, 'no text character');
  const heart = chips.match(/\{#if [^}]*isFavorite\(s\.id, a\.id\)\}(<span class="cover-heart cover-chip"[^>]*>)<Icon name="heart" size=\{small \? 13 : 17\} \/><\/span>\{\/if\}/);
  assert.ok(heart, `the icon set's heart, as large as Play's icon, on favourites only: ${chips}`);
  assert.match(heart[1], /class:small/, 'small on a small cover, as Play is');
  assert.match(heart[1], /role="img" aria-label="Favourite"/, 'a mark: named, not a button');
  assert.match(source('crates/CoverPlay.svelte'), /small \? 13 : 17/, "Play's icon the same size");
  assert.match(source('crates/CoverPlay.svelte'), /class="cover-play cover-chip"/, "Play wears the cover's chip, as the heart");

  // Each drawn as the cascade gives it, from the page's rules (app.css: the cover's chip) and its component's.
  const page = { css: pageStyle(), scoped: false };
  const play = { css: style('crates/CoverPlay.svelte'), scoped: true };
  const own = { css: style('library/AlbumShelf.svelte'), scoped: true };
  const [ring, small] = [drawn([page, play], ['cover-play', 'cover-chip']), drawn([page, play], ['cover-play', 'cover-chip', 'small'])];
  const mark = drawn([page, own], ['cover-heart', 'cover-chip']);
  for (const prop of ['width', 'height', 'border-radius', 'background', 'color', 'box-shadow'])
    assert.equal(mark[prop], ring[prop], `${prop} as Play's`);
  assert.equal(mark.background, 'var(--accent)', 'green');
  assert.equal(mark.color, 'var(--accent-text)', 'dark');
  assert.equal(mark['pointer-events'], 'none', 'a tap goes to the cover under it');
  const smaller = drawn([page, own], ['cover-heart', 'cover-chip', 'small']);
  for (const prop of ['width', 'height']) assert.equal(smaller[prop], small[prop], `small: ${prop} as Play's`);
  const css = own.css;
  assert.equal(value(rule(css, '.cover-heart :global(svg)'), 'fill'), 'currentColor', 'filled');
});
