"""Which lines of a Rust file are tests, as the steps read the compiler's index (unit_edges, file_edges): each item under a
test attribute (#[cfg(test)], the test-utils feature's, #[test], #[tokio::test]) by its braces, and everything from the
file's floor on: the first #[cfg(test)] module written in place with no production item after it (the tests' module, and
what follows it). A test item before it (a test-only `use`, a helper, a tests' module in the middle) is its own lines alone:
production after it stays production; a production item is one starting at a line's start, outside every test item.
Pure: a file's lines in, line numbers (0-based) out."""
import re

MOD = re.compile(r'^\s*(pub(\([a-z]+\))?\s+)?mod\s+\w+\s*\{')
TEST_ATTR = re.compile(r'^\s*#\[(cfg\((test|any\(test,\s*feature\s*=\s*"test-utils"\))\)|(tokio::)?test(\(.*\))?)\]')
ITEM = re.compile(r'^(pub(\([a-z]+\))?\s+)?((async|unsafe|const)\s+)*(fn|impl|struct|enum|trait|const|static|type|mod|use|macro_rules!)\b')
RAW = re.compile(r'b?r(#*)"')
CHAR = re.compile(r"'(\\(u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^'\\])'")


def code_lines(lines):
    """Each line as code: its strings, chars and comments blanked, each over as many lines as it runs (a raw string, a
    string, a block comment), so braces in them never count. The lines keep their count and lengths."""
    text, out, i = '\n'.join(lines), [], 0
    blank = lambda s: ''.join(c if c == '\n' else ' ' for c in s)  # noqa: E731
    while i < len(text):
        c = text[i]
        word = i > 0 and (text[i - 1].isalnum() or text[i - 1] == '_')
        raw = None if word else RAW.match(text, i)
        if text.startswith('//', i):
            end = text.find('\n', i)
            end = len(text) if end < 0 else end
        elif text.startswith('/*', i):
            depth, end = 1, i + 2
            while end < len(text) and depth:
                if text.startswith('/*', end):
                    depth, end = depth + 1, end + 2
                elif text.startswith('*/', end):
                    depth, end = depth - 1, end + 2
                else:
                    end += 1
        elif raw:
            close = '"' + raw.group(1)
            end = text.find(close, raw.end())
            end = len(text) if end < 0 else end + len(close)
        elif c == '"':
            end = i + 1
            while end < len(text) and text[end] != '"':
                end += 2 if text[end] == '\\' else 1
            end = min(end + 1, len(text))
        elif c == "'" and CHAR.match(text, i):
            end = CHAR.match(text, i).end()
        else:
            out.append(c)
            i += 1
            continue
        out.append(blank(text[i:end]))
        i = end
    return ''.join(out).split('\n')


def test_floor(lines, ranges=None):
    """The line everything from which is tests: the first #[cfg(test)] heading a module written in place (`mod tests {`),
    its other attributes between them, with no production item after it; none without one."""
    ranges = test_ranges(lines) if ranges is None else ranges
    production = [k for k, l in enumerate(lines) if ITEM.match(l) and not any(a <= k <= b for a, b in ranges)]
    for i, l in enumerate(lines):
        if not l.strip().startswith('#[cfg(test)]'):
            continue
        j = i + 1
        while j < len(lines) and lines[j].strip().startswith('#['):
            j += 1
        if j < len(lines) and MOD.match(lines[j]) and not any(k > i for k in production):
            return i
    return None


def test_ranges(lines):
    """Each item under a test attribute: its first and last line, by its braces (one ending in `;` without any, alone; a
    field, a struct literal's field or an enum's variant, its first line ending in `,` without any, alone), read in its
    code alone ([`code_lines`])."""
    out, i, code = [], 0, code_lines(lines)
    while i < len(lines):
        if TEST_ATTR.match(lines[i]):
            depth, j, opened = 0, i, False
            first = next((k for k in range(i + 1, len(lines)) if not lines[k].strip().startswith('#[')), len(lines))
            while j < len(lines):
                t = code[j] if j > i else ''
                if not opened and t.rstrip().endswith(';') and '{' not in t:
                    break
                if not opened and j == first and t.rstrip().endswith(',') and '{' not in t:
                    break
                if not opened and depth + t.count('{') - t.count('}') < 0:
                    j -= 1  # the block holding the attribute closed: its item ended before this line
                    break
                depth += t.count('{') - t.count('}')
                opened = opened or '{' in t
                if opened and depth <= 0:
                    break
                j += 1
            out.append((i, j))
            i = j + 1
        else:
            i += 1
    return out


class TestLines:
    """A file's test lines, worked out once: `is_test(line)`."""

    def __init__(self, lines):
        self.ranges = test_ranges(lines)
        self.floor = test_floor(lines, self.ranges)

    def is_test(self, line):
        if self.floor is not None and line >= self.floor:
            return True
        return any(a <= line <= b for a, b in self.ranges)


def test_mod_files(path, lines):
    """The files of the modules `path` declares under a test cfg (`#[cfg(test)]`, or with the test-utils feature): one with
    `#[path = "x.rs"]` names x.rs beside `path`, the compiler's reading; else a module of `a.rs` lies in `a/` (of `mod.rs`,
    `lib.rs` or `main.rs`, beside it), as `name.rs` or `name/mod.rs`. Paths with `/`."""
    out, here = [], path.rsplit('/', 1)[0] if '/' in path else ''
    name = path.rsplit('/', 1)[-1]
    base = here if name in ('mod.rs', 'lib.rs', 'main.rs') else path[:-3]
    for i, line in enumerate(lines):
        if not re.match(r'^\s*#\[cfg\((test|any\(test,\s*feature\s*=\s*"test-utils"\))\)\]', line):
            continue
        j, given = i + 1, None
        while j < len(lines) and lines[j].strip().startswith('#['):
            p = re.match(r'^\s*#\[path\s*=\s*"([^"]+)"\]', lines[j])
            given = p.group(1) if p else given
            j += 1
        m = re.match(r'^\s*(pub(\([a-z]+\))?\s+)?mod\s+(\w+)\s*;', lines[j]) if j < len(lines) else None
        if not m:
            continue
        if given:
            out.append(f'{here}/{given}' if here else given)
        else:
            out.extend([f'{base}/{m.group(3)}.rs', f'{base}/{m.group(3)}/mod.rs'])
    return out
