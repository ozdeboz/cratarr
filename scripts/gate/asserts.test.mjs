// Every test asserts (asserts.mjs; 0.20's gate, the owner 2026-12-13), by hand vectors in each language. Run by the gate's plan
// step (`node --test scripts/gate/*.test.mjs`).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { blank, helpers, proven, silent, tests } from './asserts.mjs';

const texts = (files) => new Map(Object.entries(files));
const silentIn = (files, named = []) => {
  const t = texts(files);
  return silent([...t], proven(t, helpers(named.join('\n'))).ok, t).out;
};

test("a comment's or a string's words and brackets are no code: blanked, every offset kept", () => {
  const rust = 'let s = "assert!(x) {"; // assert!(y)\nlet r = r#"panic!("{")"#; let c = \'{\'; fn f<\'a>(x: &\'a str) {}';
  const b = blank(rust, 'rust');
  assert.equal(b.length, rust.length);
  assert.equal(b.split('\n').length, 2);
  assert.doesNotMatch(b, /assert|panic|\{.*\{.*\{/);
  assert.match(b, /fn f<'a>\(x: &'a str\) \{\}/, "a lifetime is code");
  const node = "const a = `x ${'}'} assert(1)`; /* assert(2) */ const r = /assert\\(/; f(a / 2 / 3)";
  assert.doesNotMatch(blank(node, 'node'), /assert/);
  assert.match(blank(node, 'node'), /f\(a \/ 2 \/ 3\)/, 'a division is no regex');
  assert.doesNotMatch(blank('val s = """assert(1)"""; val t = "${"assert(2)"}"', 'kotlin'), /assert/);
});

test("a test is found by its own marker, its name and line kept", () => {
  const rust = '#[test]\nfn a() { assert!(true); }\n\n#[tokio::test(flavor = "multi_thread")]\n#[allow(x, reason = "y")]\nasync fn b() {}\nfn not_one() {}';
  assert.deepEqual(tests(rust, 'rust').map((t) => [t.name, t.line]), [['a', 2], ['b', 6]]);
  const kotlin = 'class T {\n    @Test\n    fun `reads a file`() { assertTrue(x) }\n    fun helper() {}\n}';
  assert.deepEqual(tests(kotlin, 'kotlin').map((t) => t.name), ['reads a file']);
  const node = "test('one', () => {});\nit(\"two\", async () => {});\nt.test('a subtest, no test of its own', () => {});";
  assert.deepEqual(tests(node, 'node').map((t) => [t.name, t.line]), [['one', 1], ['two', 2]]);
});

test('a test whose body names no assertion is silent; the language\'s own assertions, should_panic and a throw are not', () => {
  const out = silentIn({
    'a.rs': '#[test]\nfn quiet() { let _ = f().ok(); }\n#[test]\nfn loud() { assert_eq!(1, 1); }\n#[test]\n#[should_panic]\nfn panics() { f(); }',
    'A.kt': 'package x\nclass A {\n  @Test fun quiet() { f() }\n  @Test fun loud() { assertEquals(1, 1) }\n  @Test(expected = E::class) fun throws() { f() }\n}',
    'a.test.mjs': "test('quiet', () => { f(); });\ntest('loud', () => { assert.equal(1, 1); });\ntest('throws', () => { if (!f()) throw new Error('no'); });",
  });
  assert.deepEqual(out.sort(), ['A.kt:3\tquiet', 'a.rs:2\tquiet', 'a.test.mjs:1\tquiet'].sort());
});

test('a tool ignored as no test at all is passed over; any other ignored test must assert', () => {
  const out = silentIn({ 'a.rs': '#[test]\n#[ignore = "not a test: a lab tool"]\nfn tool() { run(); }\n#[test]\n#[ignore = "the end-to-end suite"]\nfn suite() { run(); }' });
  assert.deepEqual(out, ['a.rs:6\tsuite']);
});

test("a named helper counts where its file's is the one called: its own file, imported from there, named by its module", () => {
  const files = {
    'web/tests/a.test.ts': "import { near } from './near';\ntest('imported', () => { near(1, 1); });",
    'web/tests/near.ts': 'export const near = (a, b) => assert.ok(Math.abs(a - b) < 1e-9);',
    'web/tests/b.test.ts': "const near = (a, b) => a - b;\ntest('its own near, no assertion', () => { near(1, 1); });",
    'server/x/src/generated.rs': 'pub fn current<T>(s: &str) { assert_eq!(kept(s), fresh(s)); }',
    'server/y/src/lib.rs': 'use cratarr_test_utils::generated::current;\n#[test]\nfn uses_it() { current::<T>("t"); }',
    'server/z/src/lib.rs': 'fn current<T>(_: &str) {}\n#[test]\nfn another_current() { current::<T>("t"); }',
  };
  const named = ['web/tests/near.ts\tnear\ttwo numbers close', 'server/x/src/generated.rs\tcurrent\tthe kept type is the fresh one'];
  assert.deepEqual(silentIn(files, named).sort(), ['server/z/src/lib.rs:3\tanother_current', 'web/tests/b.test.ts:2\tits own near, no assertion']);
});

test('a child module reaches its parent\'s helper by `super`', () => {
  const files = { 'server/a/src/artist/mod.rs': 'fn check(x: u8) { assert!(x > 0); }', 'server/a/src/artist/tests.rs': 'use super::*;\n#[test]\nfn child() { check(1); }' };
  assert.deepEqual(silentIn(files, ['server/a/src/artist/mod.rs\tcheck\tx is positive']), []);
});

test('the list: each line its file, name and reason; a helper not defined there with an assertion is refused', () => {
  assert.throws(() => helpers('web/tests/near.ts\tnear\n'), /reason/);
  assert.throws(() => helpers('near\n'), /<file>/);
  const t = texts({ 'web/tests/h.ts': 'function quiet() { return 1; }\nfunction loud() { quiet(); assert.ok(1); }\nfunction through() { loud(); }' });
  const named = helpers('web/tests/h.ts\tquiet\tx\nweb/tests/h.ts\tloud\tx\nweb/tests/h.ts\tthrough\tx\nweb/tests/gone.ts\tnear\tx\n');
  const { ok, not } = proven(t, named);
  assert.deepEqual(ok.map((h) => h.name).sort(), ['loud', 'through'], 'a helper calling a named one that asserts asserts');
  assert.deepEqual(not.map((h) => h.name).sort(), ['near', 'quiet']);
});
