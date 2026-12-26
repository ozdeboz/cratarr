// The stand-in held to the real server's answers (0.20's tiers and gaps; after Fowler's contract tests and verified fakes):
// the same calls asked of both, and their answers' shapes compared, not their data. A finding is what the stand-in says that
// the server never does: a key the server's answer has not, or a value of another type. What the server says and the
// stand-in leaves out is listed apart, not a finding: the stand-in stands in for what the page reads, not for all of it. A
// null on either side fits any type (a value the server may leave empty); an empty list says nothing of its items' shape.
// Run weekly by the gate's contract step (e2e/contract.check.mjs), never blocking.

/** The calls asked of both: every JSON answer the stand-in gives with no state of its own (e2e/standin.mjs). */
export const CALLS = ['/api/health', '/api/me', '/api/me/preferences', '/api/capabilities', '/api/albums', '/api/players'];

/** A value's kind: `null`, `array`, `object`, or its JavaScript type. */
export function kindOf(value) {
  if (value === null) return 'null';
  if (Array.isArray(value)) return 'array';
  return typeof value;
}

/** Two answers' shapes compared from `at` (a path like `albums[].title`): `{ findings, alone }`, the stand-in's drift and
 *  the server's keys the stand-in leaves out. */
export function drift(real, standin, at = '') {
  const findings = [];
  const alone = [];
  const step = (key) => (at ? `${at}.${key}` : key);
  const server = kindOf(real);
  const stand = kindOf(standin);
  if (server === 'null' || stand === 'null') return { findings, alone };
  if (server !== stand) return { findings: [`${at}: the server's ${server}, the stand-in's ${stand}`], alone };
  if (server === 'array') {
    return real.length && standin.length ? drift(real[0], standin[0], `${at}[]`) : { findings, alone };
  }
  if (server !== 'object') return { findings, alone };
  for (const key of Object.keys(standin)) {
    if (!Object.hasOwn(real, key)) {
      findings.push(`${step(key)}: the stand-in's alone`);
      continue;
    }
    const inner = drift(real[key], standin[key], step(key));
    findings.push(...inner.findings);
    alone.push(...inner.alone);
  }
  for (const key of Object.keys(real)) if (!Object.hasOwn(standin, key)) alone.push(step(key));
  return { findings, alone };
}
