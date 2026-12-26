// DL2: the page's record rules go with the sheets that drew them. What a record not had shows, its editions' lines and a copy's
// rights and plays are the server's (RV9, RS4, CN12); the list-place helpers move unchanged to lib/records/recordPage.ts with their tests.
// Red first: recordNotHad.ts and editions.ts stood, copiesRule.ts held the rights and plays.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';

const SRC = new URL('../src/', import.meta.url);
const read = (f: string) => readFileSync(new URL(f, SRC), 'utf8').replace(/\r\n/g, '\n');
const exported = (text: string, name: string) => new RegExp(`export (?:async )?(?:function|const|type) ${name}\\b`).test(text);

test("a record not had's page and its editions' lines are the server's: their modules went", () => {
  for (const f of ['lib/recordNotHad.ts', 'lib/editions.ts']) assert.ok(!existsSync(new URL(f, SRC)), `${f} is still on the page`);
});

test("a copy's rights and plays left copiesRule; its dots stay until the lists move (§9), offersOf until RS15", () => {
  const rule = read('lib/library/copiesRule.ts');
  for (const f of ['mayEdit', 'copyPlaying', 'copyLines', 'playFromEntries', 'moveEntries', 'replaceEntries', 'deleteEntries']) assert.ok(!exported(rule, f), `copiesRule.ts still exports ${f}`);
  for (const f of ['dotsOf', 'recordOn', 'librariesOf', 'offersOf']) assert.ok(exported(rule, f), `copiesRule.ts lost ${f}`);
});

test('the list-place helpers and the list words live in lib/records/recordPage.ts', () => {
  const page = read('lib/records/recordPage.ts');
  for (const f of ['emptyLine', 'emptyPlace', 'keptRows', 'sectionPlace', 'listCount', 'albumRowSub']) assert.ok(exported(page, f), `recordPage.ts lacks ${f}`);
  // The editions' words are said with the library's cards (APP-5); records names them again.
  for (const f of ['editionsMark', 'withEditions']) assert.ok(exported(read('lib/library/editions.ts'), f), `library/editions.ts lacks ${f}`);
  assert.match(page, /^export \{ editionsMark, withEditions \} from '\.\.\/library\/editions';$/m, 'recordPage.ts names the editions\' words again');
  // The look-again backoff is said in core, where the API client's own asks again take it too (APP-5); records names it again.
  assert.ok(exported(read('lib/core/pollEvery.ts'), 'lookAgainAfter'), 'core/pollEvery.ts lacks lookAgainAfter');
  assert.match(page, /^export \{ lookAgainAfter \} from '\.\.\/core\/pollEvery';$/m, 'recordPage.ts names lookAgainAfter again');
});
