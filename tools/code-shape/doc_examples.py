"""The doc examples of a tree and of the same tree moved, compared by what they prove (0.20's landing; census 14).

    python -I tools/code-shape/doc_examples.py <base's server folder> <moved tree's server folder> <work folder, not there yet>

A `compile_fail` example passes whatever stops it, so one the move left without its trait stays green and guards nothing. Each
tree is copied into the work folder with its `compile_fail` examples written `no_run`, so cargo says why each does not
compile, and its doctests run there. An example is known by its code with paths cut to their last segment and hidden `use`
lines left out. Named, and failing: an example in one tree alone, one whose error codes differ, one with no code at all
(it compiles: it guards nothing), and an ordinary example that fails in either tree. Beside cargo it needs nothing.
"""
import collections
import os
import re
import shutil
import subprocess
import sys

FENCE = re.compile(r'^(\s*(?:///|//!) ?\s*)```(\S*)\s*$')
MARK = re.compile(r'^\s*(?:///|//!) ?')
RUST = {'', 'rust', 'no_run', 'should_panic', 'compile_fail'}


def key(code):
    """An example's code as the move leaves it: no paths before a name, no hidden use, no spacing."""
    kept = [line for line in code if not re.match(r'\s*#\s*use\s', line)]
    return re.sub(r'\s+', '', re.sub(r'\b(?:[A-Za-z_][A-Za-z0-9_]*::)+', '', '\n'.join(kept)))


def examples(lines):
    """Each Rust example of a file's `lines`: its fence's index, its word and its code."""
    out, i = [], 0
    while i < len(lines):
        fence = FENCE.match(lines[i])
        if not fence:
            i += 1
            continue
        end = next((j for j in range(i + 1, len(lines)) if FENCE.match(lines[j])), len(lines))
        if fence.group(2) in RUST:
            out.append((i, fence.group(2), [MARK.sub('', line) for line in lines[i + 1:end]]))
        i = end + 1
    return out


def codes(text):
    """The error codes a doctest run says, by its test's file and line; a failure with none is `?`."""
    said, at = collections.defaultdict(set), None
    for line in text.split('\n'):
        head = re.match(r'---- (\S+\.rs) - .*\(line (\d+)\).* stdout ----', line)
        if head:
            at = (head.group(1).replace('\\', '/'), int(head.group(2)))
            said[at].add('?')
        elif line.startswith('failures:'):
            at = None
        elif at:
            said[at].update(re.findall(r'^error\[(E\d+)\]', line))
    return {at: sorted(found - {'?'}) or ['?'] for at, found in said.items()}


def read(server, work):
    """The examples of the tree at `server` as (word, codes, place), by their keys."""
    tree = os.path.join(work, 'tree', 'server')
    shutil.copytree(os.path.dirname(os.path.abspath(server)), os.path.dirname(tree), symlinks=True,
                    ignore=shutil.ignore_patterns('target', 'node_modules', '.git', '.gate'))
    found = {}
    for folder, _, names in os.walk(tree):
        for name in (n for n in names if n.endswith('.rs')):
            path = os.path.join(folder, name)
            with open(path, encoding='utf-8', newline='') as f:
                lines = f.read().split('\n')
            for at, word, code in examples(lines):
                found[(os.path.relpath(path, tree).replace(os.sep, '/'), at + 1)] = (word, key(code))
                if word == 'compile_fail':
                    lines[at] = lines[at].replace('compile_fail', 'no_run')
            with open(path, 'w', encoding='utf-8', newline='') as f:
                f.write('\n'.join(lines))
    env = dict(os.environ, CARGO_TARGET_DIR=os.path.join(work, 'target'))
    run = subprocess.run(['cargo', 'test', '--locked', '--workspace', '--doc', '--no-fail-fast'], cwd=tree, env=env,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding='utf-8', errors='replace')
    with open(os.path.join(work, 'doctests.txt'), 'w', encoding='utf-8') as f:
        f.write(run.stdout)
    shutil.rmtree(env['CARGO_TARGET_DIR'], ignore_errors=True)
    ran = {(m.group(1).replace('\\', '/'), int(m.group(2))) for m in re.finditer(r'^test (\S+\.rs) - .*\(line (\d+)\)', run.stdout, re.M)}
    said, out = codes(run.stdout), collections.defaultdict(list)
    for place, (word, known) in sorted(found.items()):
        if place in ran:
            out[known].append((word, said.get(place, []), f'{place[0]}:{place[1]}'))
    return out


def judge(base, moved):
    """What differs between the examples of the base and of the moved tree, a line each."""
    wrong = []
    for known in sorted(set(base) | set(moved)):
        was, now = base.get(known, []), moved.get(known, [])
        if len(was) != len(now):
            wrong.append(f'{len(was)} before, {len(now)} after: {", ".join(x[2] for x in was + now)}')
            continue
        for (word, before, _), (_, after, place) in zip(was, now):
            if word == 'compile_fail' and (before != after or not after):
                wrong.append(f'{place}: must not compile: {" ".join(before) or "compiles"} before, {" ".join(after) or "compiles"} after')
            elif word != 'compile_fail' and (before or after):
                wrong.append(f'{place}: fails: {" ".join(before) or "passes"} before, {" ".join(after) or "passes"} after')
    return wrong


def main():
    if len(sys.argv) != 4 or os.path.exists(sys.argv[3]):
        sys.exit(__doc__)
    trees = [read(server, os.path.join(sys.argv[3], name)) for server, name in ((sys.argv[1], 'base'), (sys.argv[2], 'moved'))]
    wrong = judge(*trees)
    counts = [collections.Counter(word or 'run' for found in tree.values() for word, _, _ in found) for tree in trees]
    print(f'doc examples: base {sum(counts[0].values())} {dict(counts[0])}, moved {sum(counts[1].values())} {dict(counts[1])}')
    print('\n'.join(wrong) if wrong else 'each proves the same: the same errors where it must not compile, none elsewhere')
    sys.exit(1 if wrong else 0)


if __name__ == '__main__':
    main()
