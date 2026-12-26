// Every test asserts (0.20's gate, the owner 2026-12-13, by question): a test whose body names no assertion fails the gate, in
// each of the four codebases' languages: the server's Rust, the page's, the gate's and the desktop app's Node tests, and the
// Android app's Kotlin. An assertion is the language's own (Rust's assert macros and panic!, a should_panic test; node:assert;
// JUnit's and kotlin.test's assert functions and fail; a throw in Node) or a call of a helper named in test-asserts.txt: the
// file defining it, its name, why it asserts. A named helper must be defined there with an assertion in its own body, so the
// list never names one that checks nothing (SonarQube's S2699 and its customAssertionMethods, by definition here), and its
// call counts only where that file's helper is the one called: in its own file, a file importing it from there (Node), naming
// it by its module's path or its parent's `super` (Rust), or in its package (Kotlin). A Rust test ignored as no test at all,
// `#[ignore = "not a test: …"]` (a measurement or a tool run by hand; the owner, 2026-12-13), is passed over.
//
//   node scripts/gate/asserts.mjs [repo]
//
// Read from the source text with its comments and its strings' insides blanked, so neither a word in a comment nor a brace in a
// string counts. A test is found by its own marker: Rust's #[test] or #[<runtime>::test], Kotlin's @Test, node:test's test()
// or it().

import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { pathToFileURL } from 'node:url';

const space = (s) => s.replace(/[^\n]/g, ' ');

/** `text` with its comments and its string and character literals' insides blanked (newlines kept, every offset the same):
 * `lang` rust, kotlin or node (JavaScript and TypeScript). */
export function blank(text, lang) {
  let out = '';
  let i = 0;
  const n = text.length;
  let last = ''; // the last significant code character, for a JavaScript regex literal
  let word = ''; // the last word, for one after `return` and the like
  const skip = (to) => {
    out += space(text.slice(i, to));
    i = to;
  };
  const quoted = (q, at) => {
    // from the opening quote at `at`, to past the closing one; a backslash escapes
    let j = at + 1;
    while (j < n && text[j] !== q) j += text[j] === '\\' ? 2 : 1;
    return Math.min(j + 1, n);
  };
  const nested = (at) => {
    // a /* */ comment, nested where the language nests them (Rust, Kotlin); JavaScript's ends at the first */
    let depth = 0;
    let j = at;
    while (j < n) {
      if (text.startsWith('/*', j)) {
        depth++;
        j += 2;
      } else if (text.startsWith('*/', j)) {
        depth--;
        j += 2;
        if (depth === 0 || lang === 'node') return j;
      } else j++;
    }
    return n;
  };
  const template = (at) => {
    // a JavaScript template from its backtick: its text and its ${…} parts, nested templates and strings within
    let j = at + 1;
    while (j < n && text[j] !== '`') {
      if (text[j] === '\\') j += 2;
      else if (text.startsWith('${', j)) {
        let depth = 1;
        j += 2;
        while (j < n && depth > 0) {
          const c = text[j];
          if (c === '{') depth++;
          else if (c === '}') depth--;
          if (c === '`') j = template(j);
          else if (c === '"' || c === "'") j = quoted(c, j);
          else j++;
        }
      } else j++;
    }
    return Math.min(j + 1, n);
  };
  const kotlinString = (at) => {
    // "…" or """…""", ${…} parts within
    const raw = text.startsWith('"""', at);
    let j = at + (raw ? 3 : 1);
    while (j < n) {
      if (raw ? text.startsWith('"""', j) : text[j] === '"') {
        let end = j + (raw ? 3 : 1);
        while (raw && text[end] === '"') end++;
        return end;
      }
      if (!raw && text[j] === '\\') j += 2;
      else if (text.startsWith('${', j)) {
        let depth = 1;
        j += 2;
        while (j < n && depth > 0) {
          if (text[j] === '{') depth++;
          else if (text[j] === '}') depth--;
          j = text[j] === '"' ? kotlinString(j) : j + 1;
        }
      } else j++;
    }
    return n;
  };
  const regexOk = () => !last || '(,=:[!&|?{};+-*%<>~^'.includes(last) || ['return', 'typeof', 'case', 'in', 'of', 'delete', 'void', 'throw', 'new', 'yield', 'await'].includes(word);
  while (i < n) {
    const c = text[i];
    if (text.startsWith('//', i)) {
      const end = text.indexOf('\n', i);
      skip(end < 0 ? n : end);
    } else if (text.startsWith('/*', i)) skip(nested(i));
    else if (lang === 'rust' && /[rb]/.test(c) && !/[\w]/.test(text[i - 1] ?? '') && /^(?:b?r#*"|b")/.test(text.slice(i, i + 8))) {
      const m = /^(b?r)(#*)"/.exec(text.slice(i, i + 260));
      if (m) {
        const close = '"' + m[2];
        const end = text.indexOf(close, i + m[0].length);
        skip(end < 0 ? n : end + close.length);
      } else skip(quoted('"', i + 1));
      last = '"';
    } else if (c === '"' && lang === 'kotlin') {
      skip(kotlinString(i));
      last = '"';
    } else if (c === '"' || (c === "'" && lang === 'node')) {
      skip(quoted(c, i));
      last = '"';
    } else if (c === "'") {
      // Rust or Kotlin: a character literal ('a', '\n', '\u{1F600}'), else a Rust lifetime or label
      const m = /^'(?:\\(?:u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|.)|[^\\'\n])'/u.exec(text.slice(i, i + 12));
      if (m) {
        skip(i + m[0].length);
        last = '"';
      } else {
        out += c;
        i++;
      }
    } else if (c === '`' && lang === 'node') {
      skip(template(i));
      last = '"';
    } else if (c === '/' && lang === 'node' && regexOk()) {
      let j = i + 1;
      let inClass = false;
      while (j < n && text[j] !== '\n' && (inClass || text[j] !== '/')) {
        if (text[j] === '\\') j++;
        else if (text[j] === '[') inClass = true;
        else if (text[j] === ']') inClass = false;
        j++;
      }
      while (/[a-z]/.test(text[j + 1] ?? '')) j++;
      skip(Math.min(j + 1, n));
      last = '"';
    } else {
      out += c;
      i++;
      if (/\w|\$/.test(c)) {
        word = /[\w$]/.test(text[i - 2] ?? '') ? word + c : c;
        last = 'a';
      } else if (!/\s/.test(c)) {
        last = c;
        word = '';
      }
    }
  }
  return out;
}

/** From the opening bracket at `at`, the offset past its closing one, in blanked code. */
function closing(code, at) {
  const open = code[at];
  const close = { '{': '}', '(': ')', '[': ']' }[open];
  let depth = 0;
  for (let j = at; j < code.length; j++) {
    if (code[j] === open) depth++;
    else if (code[j] === close && --depth === 0) return j + 1;
  }
  return code.length;
}

const line = (text, at) => text.slice(0, at).split('\n').length;

/** The tests in a file's blanked code: `{ name, line, body, asserts }`, `asserts` true where its marker says it fails
 * by throwing (Rust's should_panic, JUnit's expected). */
export function tests(text, lang) {
  const code = blank(text, lang);
  const out = [];
  if (lang === 'rust') {
    for (const m of code.matchAll(/((?:#\[[^\]]*(?:\[[^\]]*\][^\]]*)*\]\s*)+)(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)/g)) {
      const attrs = text.slice(m.index, m.index + m[1].length);
      if (!/#\[\s*(?:\w+::)*test\b/.test(attrs) || /#\[\s*ignore\s*=\s*"not a test:/.test(attrs)) continue;
      const open = code.indexOf('{', m.index + m[0].length);
      out.push({ name: m[2], line: line(text, m.index + m[1].length), body: code.slice(open, closing(code, open)), asserts: /#\[\s*should_panic\b/.test(attrs) });
    }
  } else if (lang === 'kotlin') {
    for (const m of code.matchAll(/@Test\b(\s*\([^)]*\))?((?:\s*@\w+(?:\.\w+)*(?:\([^)]*\))?)*)\s*(?:(?:public|internal|override|open)\s+)*fun\s+(`[^`]+`|\w+)\s*\(/g)) {
      const params = m.index + m[0].length - 1;
      const after = closing(code, params);
      const open = code.indexOf('{', after);
      const eq = code.indexOf('=', after);
      const body = eq >= 0 && eq < open ? code.slice(eq, code.indexOf('\n', eq)) : code.slice(open, closing(code, open));
      out.push({ name: m[3].replaceAll('`', ''), line: line(text, m.index), body, asserts: /expected\s*=/.test(text.slice(m.index, m.index + (m[1]?.length ?? 0) + 5)) });
    }
  } else {
    for (const m of code.matchAll(/(?<![\w$.])(?:test|it)(?:\.(?:only|skip|todo))?\s*\(/g)) {
      const open = m.index + m[0].length - 1;
      const name = /^\s*(['"`])((?:\\.|(?!\1)[^\\])*)\1/s.exec(text.slice(open + 1, open + 400))?.[2] ?? '(unnamed)';
      out.push({ name: name.replace(/\s+/g, ' '), line: line(text, m.index), body: code.slice(open, closing(code, open)), asserts: false });
    }
  }
  return out;
}

/** The language's own assertions, in blanked code. */
const BUILT_IN = {
  rust: /\b(?:assert|assert_eq|assert_ne|assert_matches|debug_assert|debug_assert_eq|debug_assert_ne|prop_assert|prop_assert_eq|prop_assert_ne|panic|unreachable)!/,
  kotlin: /\b(?:assert\w*|fail)\s*(?:<[^>]*>\s*)?[({]/,
  node: /(?<![\w$])assert\s*[.(]|\bthrow\b/,
};

/** A call of the helper `name`, never a method of that name (Rust's `.ok()` is no helper `ok`). */
const called = (name, lang) => new RegExp(lang === 'rust' ? `(?<![\\w.])${name}\\s*(?:!\\s*[({[]|::<[^>]*>\\s*\\(|\\()` : `(?<![\\w$.])${name}\\s*(?:<[^>]*>\\s*)?\\(`);

/** A file's language by its name: rust, kotlin or node. */
export const langOf = (path) => (path.endsWith('.rs') ? 'rust' : path.endsWith('.kt') ? 'kotlin' : 'node');

/** test-asserts.txt: the file defining a helper, its name, why it asserts, tab-separated: `{ file, name, lang }` each. A line
 * without its reason throws: each is a decision. */
export function helpers(text) {
  const out = [];
  for (const l of text.replaceAll('\r', '').split('\n')) {
    if (!l.trim() || l.startsWith('#')) continue;
    const [file, name, why] = l.split('\t');
    if (!file || !/^[\w$]+$/.test(name ?? '')) throw new Error(`test-asserts.txt: "${l}" is no <file>\\t<name>\\t<why>`);
    if (!why?.trim()) throw new Error(`test-asserts.txt: "${l}" gives no reason`);
    out.push({ file, name, lang: langOf(file) });
  }
  return out;
}

const dirOf = (p) => p.slice(0, p.lastIndexOf('/') + 1);
const stem = (p) => p.slice(p.lastIndexOf('/') + 1).replace(/\.[^.]*$/, '');

/** The file a relative import names from `from`, if one of `known` (its extension given or not). */
function resolved(from, spec, known) {
  if (!spec.startsWith('.')) return null;
  const parts = [];
  for (const part of (dirOf(from) + spec).split('/')) {
    if (part === '..') parts.pop();
    else if (part !== '.') parts.push(part);
  }
  const base = parts.join('/');
  return [base, `${base}.mjs`, `${base}.js`, `${base}.ts`].find((p) => known.has(p)) ?? null;
}

/** A Rust file's module name as a path names it: its stem, its folder's for mod.rs or lib.rs. */
function moduleName(path) {
  const s = stem(path);
  return s === 'mod' || s === 'lib' ? stem(dirOf(path).slice(0, -1)) : s;
}

/** Whether `helper` ({ file, name, lang }) is the one a call of its name in `path` (its text `text`) calls. */
export function reaches(path, text, helper, known) {
  const { file, name, lang } = helper;
  if (path === file) return true;
  if (lang === 'node') {
    for (const m of text.matchAll(/\bimport\s*\{([^}]*)\}\s*from\s*['"]([^'"]+)['"]/g)) {
      if (m[1].split(',').some((n) => n.trim() === name || n.trim().startsWith(`${name} `)) && resolved(path, m[2], known) === file) return true;
    }
    return false;
  }
  if (lang === 'kotlin') {
    const pkg = (t) => /^\s*package\s+([\w.]+)/m.exec(t)?.[1];
    return pkg(text) !== undefined && pkg(text) === pkg(helper.text ?? '');
  }
  if (new RegExp(`\\b${moduleName(file)}::(?:\\{[^}]*\\b)?${name}\\b`).test(text)) return true;
  // A child module's file (a/b/c.rs, a/b/tests.rs) naming its parent's (a/b.rs, a/b/mod.rs) by `super`.
  const parent = dirOf(path).slice(0, -1);
  return (file === `${parent}.rs` || file === `${parent}/mod.rs`) && new RegExp(`\\bsuper::(?:\\*|${name}\\b|\\{[^}]*\\b${name}\\b)`).test(text);
}

/** A helper's definitions in a file's blanked code: each one's body. */
export function definitions(text, lang, name) {
  const code = blank(text, lang);
  const out = [];
  const forms = {
    rust: [new RegExp(`\\bfn\\s+${name}\\b`, 'g'), new RegExp(`\\bmacro_rules!\\s*${name}\\b`, 'g')],
    kotlin: [new RegExp(`\\bfun\\s+(?:<[^>]*>\\s*)?(?:[\\w.<>?]+\\.)?${name}\\s*\\(`, 'g')],
    node: [new RegExp(`\\bfunction\\s*\\*?\\s*${name}\\s*[<(]`, 'g'), new RegExp(`\\b(?:const|let|var)\\s+${name}\\s*(?::[^=]+)?=\\s*(?:async\\s+)?(?:function\\b|\\(|[\\w$]+\\s*=>|<)`, 'g')],
  }[lang];
  for (const form of forms) {
    for (const m of code.matchAll(form)) {
      let at = m.index + m[0].length;
      if (code[at - 1] === '(') at = closing(code, at - 1);
      const open = code.indexOf('{', at);
      const arrow = code.indexOf('=>', at);
      if (lang === 'node' && arrow >= 0 && (open < 0 || arrow < open) && !/^\s*\{/.test(code.slice(arrow + 2))) {
        const end = code.slice(arrow).search(/;|\n(?=\S)/);
        out.push(code.slice(arrow, end < 0 ? code.length : arrow + end));
      } else if (open >= 0) out.push(code.slice(open, closing(code, open)));
    }
  }
  return out;
}

/** Whether blanked code asserts: a built-in, or a call of one of `named`. */
export function asserting(body, lang, named) {
  return BUILT_IN[lang].test(body) || named.some((h) => called(h, lang).test(body));
}

/** The named helpers in reach of `path`, of those `ok`. */
const inReach = (path, text, ok, known) => ok.filter((h) => h.lang === langOf(path) && reaches(path, text, h, known)).map((h) => h.name);

/** The named helpers (`helpers`'s) defined in their file with an assertion in their own body, a helper calling another named
 * one in its reach counting once that one does; and those that are not. `texts` every file's text by its path. */
export function proven(texts, named) {
  const known = new Set(texts.keys());
  for (const h of named) h.text = texts.get(h.file);
  const ok = [];
  for (let grew = true; grew; ) {
    grew = false;
    for (const h of named) {
      if (ok.includes(h) || h.text === undefined) continue;
      const callable = inReach(h.file, h.text, ok, known);
      if (definitions(h.text, h.lang, h.name).some((b) => asserting(b, h.lang, callable))) {
        ok.push(h);
        grew = true;
      }
    }
  }
  return { ok, not: named.filter((h) => !ok.includes(h)) };
}

/** The tests in `files` (`[path, text]`) that assert nothing, `<path>:<line>\t<test>`; and how many tests were read. */
export function silent(files, ok, texts) {
  const known = new Set(texts.keys());
  const out = [];
  let count = 0;
  for (const [path, text] of files) {
    const lang = langOf(path);
    const callable = inReach(path, text, ok, known);
    for (const t of tests(text, lang)) {
      count++;
      if (!t.asserts && !asserting(t.body, lang, callable)) out.push(`${path}:${t.line}\t${t.name}`);
    }
  }
  return { out, count };
}

const SKIP = new Set(['node_modules', 'target', 'vendor', '.git', '.gate', 'build', 'dist', '.gradle', 'generated']);

function walk(dir, keep, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.isDirectory()) {
      if (!SKIP.has(e.name)) walk(join(dir, e.name), keep, out);
    } else if (keep(join(dir, e.name))) out.push(join(dir, e.name));
  }
  return out;
}

/** Each language's test files and the files its helpers may be defined in, under the repository. */
export function sources(repo) {
  const rel = (p) => relative(repo, p).replaceAll('\\', '/');
  const read = (ps) => ps.sort().map((p) => [rel(p), readFileSync(p, 'utf8')]);
  const node = (p) => /\.(?:test|e2e)\.(?:mjs|js|ts)$/.test(p);
  const nodeAny = (p) => /\.(?:mjs|js|ts)$/.test(p) && !/\.d\.ts$/.test(p);
  const roots = ['scripts', 'web/tests', 'web/e2e', 'desktop'].map((d) => join(repo, d));
  const kt = walk(join(repo, 'android'), (p) => /\/src\/(?:test|androidTest)\/.*\.kt$/.test(p.replaceAll('\\', '/')));
  const rs = read(walk(join(repo, 'server'), (p) => p.endsWith('.rs')));
  const js = read(roots.flatMap((d) => walk(d, nodeAny)));
  return {
    rust: { tests: rs, defined: rs },
    kotlin: { tests: read(kt), defined: read(kt) },
    node: { tests: js.filter(([p]) => node(p)), defined: js },
  };
}

function main() {
  const repo = process.argv[2] ?? '.';
  const named = helpers(readFileSync(join(repo, 'test-asserts.txt'), 'utf8'));
  const all = sources(repo);
  const texts = new Map(Object.values(all).flatMap((l) => l.defined));
  const { ok, not } = proven(texts, named);
  for (const h of not) console.log(`test-asserts.txt: ${h.file} ${h.name}: not defined there with an assertion`);
  let failed = not.length > 0;
  for (const [lang, { tests: files }] of Object.entries(all)) {
    const { out, count } = silent(files, ok, texts);
    console.log(`${lang}: ${count} tests in ${files.length} files, ${out.length} assert nothing`);
    for (const b of out) console.log(`  ${b}`);
    failed ||= out.length > 0;
  }
  if (failed) process.exit(1);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();
