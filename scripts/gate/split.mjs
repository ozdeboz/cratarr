// The hubs' split by owner (APP-5; the owner, 2026-12-10: the hubs that hold every owner's part split by owner, as the
// server's handles). A hub's export goes to an owner's calls.ts, so no import points up; what core, ui, the shell alone or
// nothing uses stays in the hub. Where an export goes is a why's to say, never its lowest user's alone (the page meaning
// check, meaning.mjs; the owner, 2026-12-16, by question: "List them, shrink by ruling"): dry proposes each export's lowest
// user, write moves only the exports a why file places, and writes their whys into the placements' record
// (page-placements.txt). The move is TypeScript's own Move to file: the
// moved code's imports, the hub's helpers it uses (exported, not copied) and every importer follow, a Svelte file's
// scripts handed to the language service as files beside it. Who uses an export is the language service's to say too
// (static, re-exported and lazy imports alike).
//
//   node scripts/gate/split.mjs <hub, under web/> dry|write [repository] [--why <file>]
//   dry: each export's lowest user, proposed; write: moves the exports the why file places (`<export>\t<owner>\t<why>`)

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, posix } from 'node:path';
import { pathToFileURL } from 'node:url';
import { filesUnder, placeOf, tiersOf } from './imports.mjs';
import { READERS, RECORD_HEADER } from './meaning.mjs';

const LIB = 'src/lib/';
const CALLS = 'calls.ts';
const SCRIPT = /(<script\b[^>]*>)([\s\S]*?)(<\/script>)/g;

/** A why file's text: each export's owner and why (`<export>\t<owner>\t<why>`), by its name. */
export function whysFile(text) {
  const whys = new Map();
  for (const line of text.replaceAll('\r', '').split('\n')) {
    if (!line.trim() || line.startsWith('#')) continue;
    const [name = '', owner = '', why = ''] = line.split('\t').map((f) => f.trim());
    whys.set(name, { owner, why });
  }
  return whys;
}

/** Where the split puts each export (`users`: name → its users): only where a why puts it, never by its lowest user alone.
 * The plan (name → owner), the exports left in the hub (no why), and what is wrong: a why naming no export of the hub, or
 * no owner of `owners` (when given), one empty, one by readers (a finding, which waits for the owner's ruling). */
export function placedBy(users, whys, owners = null) {
  const plan = new Map();
  const wrong = [];
  for (const [name, { owner, why }] of whys) {
    if (!users.has(name)) wrong.push(`names no export of the hub: ${name}`);
    else if (!why || !owner) wrong.push(`no why: ${name}`);
    else if (owners && !owners.has(owner)) wrong.push(`no such owner: ${name} to ${owner}`);
    else if (why.startsWith(READERS)) wrong.push(`placed by its readers: ${name} (a finding, which waits for the owner's ruling)`);
    else plan.set(name, owner);
  }
  const left = [...users.keys()].filter((name) => !whys.has(name)).sort();
  return { plan, left, wrong: wrong.sort() };
}

/** Where an export's lowest user would put it (dry's proposal), by the places that use it (`top` the shell and views): core
 * where core or ui does, or no owner; else the lowest owner on APP-5's tiers. */
export function destOf(users, tiers) {
  if (users.has('core') || users.has('ui')) return 'core';
  for (const owners of tiers) {
    const here = owners.filter((o) => users.has(o)).sort();
    if (here.length) return here[0];
  }
  return 'core';
}

/** The virtual files a Svelte file's scripts stand as, beside it: `[virtual path, text]`, in order. */
function scriptsOf(path, text) {
  return [...text.matchAll(SCRIPT)].map((m, i) => [`${path.slice(0, -'.svelte'.length)}.__svelte${i}__.ts`, m[2]]);
}

/** A Svelte file with its scripts' texts replaced, in order; its markup as it was. */
function withScripts(text, scripts) {
  let i = 0;
  return text.replace(SCRIPT, (_, open, _body, close) => `${open}${scripts[i++]}${close}`);
}

/** A language service over `files` (path under web/ → text; a Svelte file as its scripts). Returns the service, the
 * project's texts as it sees them, and a function bumping a file's version. */
function serviceOf(ts, files, options) {
  const texts = new Map();
  const svelte = new Map();
  for (const [path, text] of Object.entries(files)) {
    if (path.endsWith('.svelte')) {
      const scripts = scriptsOf(path, text);
      svelte.set(path, scripts.map(([v]) => v));
      for (const [v, t] of scripts) texts.set(v, t);
    } else if (/\.(ts|js|mjs)$/.test(path)) texts.set(path, text);
  }
  const versions = new Map();
  const root = '/w/';
  const rel = (f) => (f.startsWith(root) ? f.slice(root.length) : f);
  const host = {
    getScriptFileNames: () => [...texts.keys()].map((f) => root + f),
    getScriptVersion: (f) => String(versions.get(rel(f)) ?? 0),
    getScriptSnapshot: (f) => (texts.has(rel(f)) ? ts.ScriptSnapshot.fromString(texts.get(rel(f))) : undefined),
    getCurrentDirectory: () => root,
    getCompilationSettings: () => options,
    getDefaultLibFileName: () => '/lib.d.ts',
    fileExists: (f) => texts.has(rel(f)),
    readFile: (f) => texts.get(rel(f)),
    directoryExists: () => true,
  };
  const ls = ts.createLanguageService(host);
  const set = (f, t) => {
    texts.set(f, t);
    versions.set(f, (versions.get(f) ?? 0) + 1);
  };
  return { ls, texts, svelte, set, root, rel, versions: (f) => versions.get(f) ?? 0 };
}

/** The top-level statements of `sf` exporting `name`, as one range (overloads together); none: null. */
function rangeOf(ts, sf, name) {
  const found = sf.statements.filter((s) => {
    if (!s.modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword)) return false;
    if (ts.isVariableStatement(s)) return s.declarationList.declarations.some((d) => ts.isIdentifier(d.name) && d.name.text === name);
    return s.name?.text === name;
  });
  if (!found.length) return null;
  return { pos: found[0].getStart(sf), end: found.at(-1).getEnd() };
}

/** `text` with the named imports the moves wrote (those not in `before`) folded into one declaration per module (type-only
 * ones apart): into the file's own first import of that module where it has one, else into the first written. The file's own
 * separate imports of one module stay as they were. Never TypeScript's organize imports, which drops what a Svelte file's
 * markup uses. */
function mergedImports(ts, text, before) {
  const sf = ts.createSourceFile('x.ts', text, ts.ScriptTarget.Latest, true);
  const had = new Set(
    ts
      .createSourceFile('before.ts', before ?? '', ts.ScriptTarget.Latest, true)
      .statements.filter((s) => ts.isImportDeclaration(s))
      .map((s) => s.getText()),
  );
  const groups = new Map();
  for (const s of sf.statements) {
    const c = ts.isImportDeclaration(s) && s.importClause;
    if (!c || c.name || !c.namedBindings || !ts.isNamedImports(c.namedBindings)) continue;
    const key = `${c.isTypeOnly ? 'type ' : ''}${s.moduleSpecifier.text}`;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(s);
  }
  const changes = [];
  for (const [, all] of groups) {
    const written = all.filter((d) => !had.has(d.getText(sf)));
    const own = all.filter((d) => had.has(d.getText(sf)));
    if (!written.length || all.length < 2) continue;
    const first = own[0] ?? written[0];
    const decls = [first, ...written.filter((d) => d !== first)];
    const names = decls.flatMap((d) => d.importClause.namedBindings.elements.map((e) => e.getText(sf)));
    const type = first.importClause.isTypeOnly ? 'type ' : '';
    changes.push({ start: first.getStart(sf), end: first.getEnd(), text: `import ${type}{ ${[...new Set(names)].sort().join(', ')} } from '${first.moduleSpecifier.text}';` });
    for (const d of decls.slice(1)) {
      const end = text[d.getEnd()] === '\n' ? d.getEnd() + 1 : d.getEnd();
      changes.push({ start: d.getStart(sf), end, text: '' });
    }
  }
  for (const c of changes.sort((a, b) => b.start - a.start)) text = text.slice(0, c.start) + c.text + text.slice(c.end);
  return text;
}

const PREFERENCES = {
  quotePreference: 'single',
  importModuleSpecifierEnding: 'minimal',
  importModuleSpecifierPreference: 'relative',
  preferTypeOnlyAutoImports: true,
};

/** The texts that change when the hub's exports move as `plan` says (name → owner; core stays): `Map(path → text)`, a
 * new calls.ts among them. `files` maps paths under web/ to their texts. */
export function moveExports(files, hub, plan, options = undefined, ts = typescript()) {
  const opts = options ?? optionsOf(ts);
  const moving = [...plan].filter(([, owner]) => owner !== 'core');
  if (!moving.length) return new Map();
  const all = { ...files };
  for (const owner of new Set(moving.map(([, o]) => o))) {
    const target = `${LIB}${owner}/${CALLS}`;
    if (all[target] === undefined) all[target] = '';
  }
  const p = serviceOf(ts, all, opts);
  const format = ts.getDefaultFormatCodeSettings();
  const initial = new Map(p.texts);
  // Each moving statement's own text, put back once it has moved: the printer's style never, and an inline import from the
  // hub's own folder (`import('./x')`) reaching that folder from the owner's beside it.
  const own = new Map();
  const hubSf = p.ls.getProgram().getSourceFile(p.root + hub);
  const hubDir = posix.basename(posix.dirname(hub));
  for (const [name] of moving) {
    const r = rangeOf(ts, hubSf, name);
    if (r) own.set(name, hubSf.text.slice(r.pos, r.end).replace(/\bimport\((['"])\.\//g, `import($1../${hubDir}/`));
  }
  for (const [name, owner] of moving) {
    const sf = p.ls.getProgram().getSourceFile(p.root + hub);
    const range = rangeOf(ts, sf, name);
    if (!range) throw new Error(`split: ${hub} exports no ${name}`);
    const edits = p.ls.getEditsForRefactor(p.root + hub, format, range, 'Move to file', 'Move to file', PREFERENCES, {
      targetFile: `${p.root}${LIB}${owner}/${CALLS}`,
    });
    if (!edits) throw new Error(`split: TypeScript cannot move ${name}`);
    for (const fe of edits.edits) {
      const f = p.rel(fe.fileName);
      let t = p.texts.get(f) ?? '';
      for (const c of [...fe.textChanges].sort((a, b) => b.span.start - a.span.start)) {
        t = t.slice(0, c.span.start) + c.newText + t.slice(c.span.start + c.span.length);
      }
      p.set(f, t);
    }
  }
  for (const owner of new Set(moving.map(([, o]) => o))) {
    const target = `${LIB}${owner}/${CALLS}`;
    let text = p.texts.get(target);
    const sf = ts.createSourceFile(target, text, ts.ScriptTarget.Latest, true);
    const puts = moving
      .filter(([, o]) => o === owner)
      .map(([name]) => [rangeOf(ts, sf, name), own.get(name)])
      .filter(([r, t]) => r && t !== undefined)
      .sort((a, b) => b[0].pos - a[0].pos);
    for (const [r, t] of puts) text = text.slice(0, r.pos) + t + text.slice(r.end);
    p.set(target, text);
  }
  p.set(hub, withReexportsBound(ts, p.texts.get(hub), files[hub]));
  for (const [f, t] of p.texts) if (p.versions(f)) p.set(f, mergedImports(ts, t, initial.get(f)));
  const out = new Map();
  for (const [path, text] of Object.entries(all)) {
    let now;
    if (p.svelte.has(path)) now = withScripts(text, p.svelte.get(path).map((v) => p.texts.get(v)));
    else now = p.texts.has(path) ? p.texts.get(path) : text;
    if (now !== (files[path] ?? '')) out.set(path, now.replace(/^\n+/, ''));
  }
  return out;
}

/** Each of the hub's exports with the places that use it: the owners (`top` the shell and views) of the files the language
 * service finds it in, and core where the hub's own code uses it outside its own statement (shared, so the hub keeps it). */
export function usersOf(files, hub, owners, options = undefined, ts = typescript()) {
  const p = serviceOf(ts, files, options ?? optionsOf(ts));
  const sf = p.ls.getProgram().getSourceFile(p.root + hub);
  const virtual = new Map([...p.svelte].flatMap(([path, vs]) => vs.map((v) => [v, path])));
  // The statements writing the hub's own module variables stay with them: an import cannot be assigned to.
  const writers = new Set();
  for (const s of sf.statements) {
    if (!ts.isVariableStatement(s) || !(s.declarationList.flags & ts.NodeFlags.Let)) continue;
    for (const d of s.declarationList.declarations) {
      if (!ts.isIdentifier(d.name)) continue;
      for (const r of p.ls.findReferences(p.root + hub, d.name.getStart(sf)) ?? []) {
        for (const ref of r.references) {
          if (!ref.isWriteAccess || p.rel(ref.fileName) !== hub) continue;
          const at = sf.statements.find((x) => x.getStart(sf) <= ref.textSpan.start && ref.textSpan.start < x.getEnd());
          if (at && at !== s) writers.add(at);
        }
      }
    }
  }
  const users = new Map();
  for (const s of sf.statements) {
    if (!s.modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword)) continue;
    const names = ts.isVariableStatement(s) ? s.declarationList.declarations.map((d) => d.name) : [s.name];
    for (const id of names) {
      if (!id || !ts.isIdentifier(id) || users.has(id.text)) continue;
      const places = new Set();
      for (const r of p.ls.findReferences(p.root + hub, id.getStart(sf)) ?? []) {
        for (const ref of r.references) {
          const f = virtual.get(p.rel(ref.fileName)) ?? p.rel(ref.fileName);
          if (f === hub) {
            const at = ref.textSpan.start;
            if (at < s.getStart(sf) || at >= s.getEnd()) places.add('core');
            continue;
          }
          if (!f.startsWith('src/')) continue;
          places.add(placeOf(f, new Map(), owners) ?? 'top');
        }
      }
      if (writers.has(s)) places.add('core');
      users.set(id.text, places);
    }
  }
  return users;
}

/** The hub's text with an import again for each name its own `export { … }` lines re-export that the moves left unbound
 * (the refactor drops an import once no moved-away code uses it, missing a local re-export), as `before` imported it. */
function withReexportsBound(ts, text, before) {
  const sf = ts.createSourceFile('hub.ts', text, ts.ScriptTarget.Latest, true);
  const bound = new Set();
  for (const s of sf.statements) {
    const c = ts.isImportDeclaration(s) && s.importClause;
    if (c?.name) bound.add(c.name.text);
    if (c?.namedBindings) {
      if (ts.isNamespaceImport(c.namedBindings)) bound.add(c.namedBindings.name.text);
      else for (const e of c.namedBindings.elements) bound.add(e.name.text);
    }
    if (ts.isVariableStatement(s)) for (const d of s.declarationList.declarations) if (ts.isIdentifier(d.name)) bound.add(d.name.text);
    else if (s.name) bound.add(s.name.text);
  }
  const old = new Map();
  for (const s of ts.createSourceFile('before.ts', before, ts.ScriptTarget.Latest, true).statements) {
    const c = ts.isImportDeclaration(s) && s.importClause;
    if (!c?.namedBindings || !ts.isNamedImports(c.namedBindings)) continue;
    for (const e of c.namedBindings.elements) old.set(e.name.text, { spec: s.moduleSpecifier.text, type: c.isTypeOnly || e.isTypeOnly, text: e.getText() });
  }
  const lines = [];
  for (const s of sf.statements) {
    if (!ts.isExportDeclaration(s) || s.moduleSpecifier || !s.exportClause || !ts.isNamedExports(s.exportClause)) continue;
    for (const e of s.exportClause.elements) {
      const name = (e.propertyName ?? e.name).text;
      const was = old.get(name);
      if (bound.has(name) || !was) continue;
      bound.add(name);
      lines.push(`import ${was.type ? 'type ' : ''}{ ${was.text.replace(/^type\s+/, '')} } from '${was.spec}';`);
    }
  }
  return lines.length ? `${lines.join('\n')}\n${text}` : text;
}

/** The compiler's options where no tsconfig is given (the vectors'). */
function optionsOf(ts) {
  return { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext, moduleResolution: ts.ModuleResolutionKind.Bundler, strict: true, noLib: true };
}

/** The compiler, the page's own (the vectors hand it to their own options). */
export const typescriptOf = () => typescript();

function typescript() {
  return createRequire(pathToFileURL(join(process.cwd(), 'web', 'package.json')))('typescript');
}

function main() {
  const args = process.argv.slice(2);
  const at = args.indexOf('--why');
  const whyFile = at >= 0 ? args[at + 1] : null;
  const [hub, mode, repo = '.'] = args.filter((_, i) => at < 0 || (i !== at && i !== at + 1));
  if (!hub || !['dry', 'write'].includes(mode) || (at >= 0 && !whyFile)) {
    console.error('<hub, under web/> dry|write [repository] [--why <file>]');
    return 2;
  }
  if (mode === 'write' && !whyFile) {
    console.error("split: write moves an export only where a why puts it (--why <file>, `<export>\\t<owner>\\t<why>`); its lowest user only proposes (dry)");
    return 1;
  }
  const web = join(repo, 'web');
  const ts = createRequire(pathToFileURL(join(web, 'package.json')))('typescript');
  const config = ts.getParsedCommandLineOfConfigFile(join(web, 'tsconfig.json'), {}, { ...ts.sys, onUnRecoverableConfigFileDiagnostic: () => {} });
  const options = { ...config.options, noEmit: true };
  const paths = ['src', 'tests'].filter((d) => existsSync(join(web, d))).flatMap((d) => filesUnder(web, d)).filter((f) => /\.(ts|svelte)$/.test(f));
  const files = Object.fromEntries(paths.map((f) => [f, readFileSync(join(web, f), 'utf8')]));
  const tiers = tiersOf(readFileSync(join(repo, 'docs/reference/spec/apps.md'), 'utf8'));
  const users = usersOf(files, hub, tiers.flat(), options, ts);
  const plan = new Map([...users].map(([name, places]) => [name, destOf(places, tiers)]));
  const counts = new Map();
  for (const owner of plan.values()) counts.set(owner, (counts.get(owner) ?? 0) + 1);
  console.log(`split: ${plan.size} exports of ${hub}, by their lowest users: ${[...counts].sort((a, b) => b[1] - a[1]).map(([o, n]) => `${o} ${n}`).join(', ')}`);
  if (mode === 'dry') {
    for (const [name, owner] of plan) console.log(`${owner}\t${name}\t${[...users.get(name)].sort().join(' ')}`);
    return 0;
  }
  const whys = whysFile(readFileSync(whyFile, 'utf8'));
  const placed = placedBy(users, whys, new Set(['core', 'ui', ...tiers.flat()]));
  if (placed.wrong.length) {
    console.error(placed.wrong.join('\n'));
    return 1;
  }
  const out = moveExports(files, hub, placed.plan, options, ts);
  for (const [path, text] of out) writeFileSync(join(web, path), text);
  const recordFile = join(repo, 'page-placements.txt');
  const lines = [...placed.plan].filter(([, owner]) => owner !== 'core').map(([name, owner]) => `web/src/lib/${owner}/${CALLS}#${name}\t${whys.get(name).why}`);
  const record = existsSync(recordFile) ? readFileSync(recordFile, 'utf8') : `${RECORD_HEADER}\n`;
  writeFileSync(recordFile, `${record.replace(/\n*$/, '\n')}${lines.map((l) => `${l}\n`).join('')}`);
  console.log(`split: ${out.size} files written; ${placed.left.length} exports left in the hub, no why given`);
  return 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
