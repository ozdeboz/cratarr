// Settings' parts in the global search (the owner, 2026-10-25: "Global search should also surface settings, and anything else
// from any other pages. It's a global search."): by their names and their rows' (lib/settings/settingsSearch), as the page's
// Basic or Advanced shows them. Registered by settings itself (lib/core/search provide), so search reads nothing of settings.
import { viewOn } from '../core/addresses';
import { inApp } from '../core/app.svelte';
import { settingsBasic } from '../core/basic.svelte';
import { me } from '../core/me.svelte';
import { installed } from '../core/offline.svelte';
import { SETTINGS } from '../core/panel.svelte';
import { matchedOn, provide } from '../core/search';
import { loadSettingsWords, settingsMatches } from './settingsSearch.svelte';
import { partsShown } from './settingsSections.svelte';

/** Registers Settings' finder, for as long as the app runs (App.svelte, as it starts: before the control pages'
 *  (lib/search/everywhere), the order the results keep for equals). */
export function provideSettingsFinder() {
  provide({
    kind: 'setting',
    label: 'Settings',
    find: (query) => {
      void loadSettingsWords();
      const basic = settingsBasic('page');
      return partsShown(me.admin, inApp, installed, basic).flatMap((x) => {
        const f = settingsMatches(x.id, x.title, query, basic);
        if (!f.title && !f.rows.length) return [];
        return [
          {
            kind: 'setting',
            subject: viewOn('settings', SETTINGS + x.id),
            title: x.title,
            sub: f.rows.length ? f.rows.slice(0, 3).join(' · ') : 'Settings',
            score: f.title ? 2 : 1,
            // Its line already names the rows found.
            matched: matchedOn(query, [{ on: 'name', text: x.title }]),
          },
        ];
      });
    },
  });
}
