"""Constructors (C-CTOR, the owner, 2026-12-17): a method building or returning its own type stays with its type, as a
method; UserData::open, FolderRules::new and Catalogue::open_as_is_with among them. Pure: the units and their text in,
each such method's type out (target.py places the method where its type goes)."""
import re


def own_type(method, units):
    """The unit of a method's own type (`units`: unit -> (file, crate, first line, lines)): the impl's type in the
    method's file, else the only one so named in its crate; none when there is no such one."""
    m = re.search(r'(?:^|/)impl#\[`?([A-Za-z_]\w*)', method.split('#', 1)[1])
    if not m:
        return None
    name, (file, crate) = m.group(1), units[method][:2]
    def named(u):
        d = u.split('#', 1)[1] if '#' in u else ''
        return d == name + '#' or d.endswith('/' + name + '#')
    found = [u for u, (f, c, *_) in units.items() if c == crate and named(u)]
    here = [u for u in found if units[u][0] == file]
    return (here or found)[0] if len(here or found) == 1 else None


def makes_own(text, name):
    """Whether a method's text (comments dropped) builds its type (`Self { .. }`, `Self(..)`, or by its name) in its
    body, or names it in what it returns."""
    text = re.sub(r'//.*', '', text)
    at = re.search(r'\bfn\b', text)
    if not at:
        return False
    sig, _, body = text[at.start():].partition('{')
    own = r'\b(?:Self|' + re.escape(name) + r')\b'
    returns = sig.split('->', 1)[1] if '->' in sig else ''
    return bool(re.search(own, returns) or re.search(own + r'\s*[{(]', body))


def makers(units, text_of):
    """Each method making its own type, to that type's unit (`text_of(file, first line, lines)`: its text)."""
    out = {}
    for u, (f, _c, first, n) in units.items():
        if not u.endswith('().') or '#' not in u:
            continue
        t = own_type(u, units)
        if t is None:
            continue
        name = t.split('#', 1)[1].rstrip('#').rsplit('/', 1)[-1]
        if makes_own(text_of(f, first, n), name):
            out[u] = t
    return out
