"""Reads rust-analyzer's SCIP index (protobuf, decoded by hand: no library) into who-references-what by crate.

SCIP: Index{1 metadata, 2 documents, 3 external_symbols}; Document{1 relative_path, 2 occurrences, 3 symbols, 4 language};
Occurrence{1 range (packed int32), 2 symbol, 3 symbol_roles}; role bit 1 = Definition.

Output (refs.json): for every symbol defined in our code, its defining file and crate, and each referencing file with a count.
Usage: python -I scip_refs.py <index.scip> <server dir>"""
import json, os, re, sys, collections

data = open(sys.argv[1], 'rb').read()
S = sys.argv[2]


def varint(b, i):
    x = s = 0
    while True:
        c = b[i]; i += 1
        x |= (c & 0x7F) << s
        if c < 0x80:
            return x, i
        s += 7


def fields(b):
    i, n = 0, len(b)
    while i < n:
        key, i = varint(b, i)
        f, wt = key >> 3, key & 7
        if wt == 0:
            v, i = varint(b, i)
        elif wt == 2:
            ln, i = varint(b, i)
            v = b[i:i + ln]; i += ln
        elif wt == 1:
            v = b[i:i + 8]; i += 8
        elif wt == 5:
            v = b[i:i + 4]; i += 4
        else:
            raise ValueError(f'wire type {wt}')
        yield f, v


# The crate a file sits in: server/crates/<dir>/... -> that crate's dir; server/src -> the binary; rules -> rules.
def crate_of(path):
    m = re.match(r'(?:server/)?crates/([^/]+)/', path)
    if m:
        return m.group(1)
    if path.startswith(('src/', 'server/src/')):
        return 'server'
    if path.startswith(('rules/', 'server/rules/')):
        return 'rules'
    return None


def is_test(path):
    return path.endswith('_tests.rs') or '/tests/' in path or '/benches/' in path


def captures(text):
    """The names a file's string literals capture as format arguments (`"{NAME}"`, `"{NAME:>4}"`), each with its 0-based
    line: comments and char literals skipped, escaped braces (`{{`) none, a raw string's read as written."""
    out, i, n = [], 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith('//', i):
            j = text.find('\n', i)
            i = n if j < 0 else j
        elif text.startswith('/*', i):
            depth, i = 1, i + 2
            while i < n and depth:
                if text.startswith('/*', i):
                    depth, i = depth + 1, i + 2
                elif text.startswith('*/', i):
                    depth, i = depth - 1, i + 2
                else:
                    i += 1
        elif c == "'":
            # A char literal ('x', '\'', '"'), else a lifetime ('a).
            m = re.match(r"'(\\.[^']*|[^\\'])'", text[i:])
            i += len(m.group(0)) if m else 1
        elif c == '"' or (c == 'r' and re.match(r'r#*"', text[i:]) and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == '_'))):
            if c == 'r':
                hashes = len(re.match(r'r(#*)"', text[i:]).group(1))
                start = i + 2 + hashes
                end = text.find('"' + '#' * hashes, start)
                end = n if end < 0 else end
                body, after = text[start:end], end + 1 + hashes
            else:
                j = i + 1
                while j < n and text[j] != '"':
                    j += 2 if text[j] == '\\' else 1
                start, body, after = i + 1, text[i + 1:j], j + 1
            for m in re.finditer(r'\{\{|\}\}|\{([A-Za-z_][A-Za-z0-9_]*)[:}]', body):
                if m.group(1):
                    out.append((text.count('\n', 0, start + m.start()), m.group(1)))
            i = after
        else:
            i += 1
    return out


def held_name(sym):
    """A const's or static's name, its symbol's last descriptor (`a/testing/KEEP.`); none for any other symbol."""
    last = sym.rsplit('/', 1)[-1]
    return last[:-1] if last.endswith('.') and not last.endswith(').') and not any(x in last for x in '#[(') else None


defs = {}                       # symbol -> (path, line)
refs = collections.defaultdict(lambda: collections.defaultdict(list))  # symbol -> path -> [lines]
# Where each inherent method is called, for the mover's call sites (steps/mover_tables):
# symbol -> path -> [[line, column, end column]].
sites = collections.defaultdict(lambda: collections.defaultdict(list))
for f, v in fields(data):
    if f != 2:
        continue
    path = None
    occs = []
    for df, dv in fields(v):
        if df == 1:
            path = dv.decode().replace('\\', '/')  # an index made on Windows names its files with `\`
        elif df == 2:
            occs.append(dv)
    if path is None or crate_of(path) is None:
        continue
    named = {}                  # a const's or static's name -> its symbol, as this file names it
    for o in occs:
        rng, sym, roles, enc = [], None, 0, []
        for of, ov in fields(o):
            if of == 7 and isinstance(ov, bytes):
                j = 0
                while j < len(ov):
                    x, j = varint(ov, j); enc.append(x)
            if of == 1:
                if isinstance(ov, bytes):
                    j = 0
                    while j < len(ov):
                        x, j = varint(ov, j); rng.append(x)
                else:
                    rng.append(ov)
            elif of == 2:
                sym = ov.decode()
            elif of == 3:
                roles = ov
        if not sym or sym.startswith('local '):
            continue
        if held_name(sym):
            named.setdefault(held_name(sym), sym)
        if roles & 1:
            defs[sym] = (path, rng[0] if rng else 0, (enc[0], enc[2] if len(enc) == 4 else enc[0]) if enc else None)
        else:
            refs[sym][path].append(rng[0] if rng else 0)
            if re.search(r'impl#\[[^\]]*\][A-Za-z_][A-Za-z0-9_]*\(\)\.$', sym) and len(rng) in (3, 4) and (len(rng) == 3 or rng[2] == rng[0]):
                sites[sym][path].append([rng[0], rng[1], rng[-1]])
    # A format string's capture of a const or static the file names (census 4: a test's `"{ANNOTATION_BEFORE}"`, its
    # import's leaf the file's only occurrence of it): a reference the index does not give.
    if named:
        try:
            text = open(os.path.join(S, path), encoding='utf-8').read()
        except OSError:
            text = ''
        for line, name in captures(text):
            if name in named:
                refs[named[name]][path].append(line)

out = {}
for sym, (path, line, span) in defs.items():
    out[sym] = {'file': path, 'line': line, 'span': span, 'crate': crate_of(path), 'test': is_test(path),
                'refs': {p: ls for p, ls in refs.get(sym, {}).items()}}
    if sym in sites:
        out[sym]['sites'] = dict(sites[sym])
json.dump(out, open(os.path.join(os.environ['CODE_SHAPE_WORK'], 'refs.json'), 'w'))
by_crate = collections.Counter(v['crate'] for v in out.values())
print(f'symbols defined in our code: {len(out)}; referenced from another file: '
      f'{sum(1 for v in out.values() if any(p != v["file"] for p in v["refs"]))}')
print('by crate:', ', '.join(f'{k} {n}' for k, n in by_crate.most_common()))
