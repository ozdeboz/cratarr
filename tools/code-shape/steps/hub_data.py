"""B1a keeps a hub's data whole (the owner, 2026-12-18: the extension traits replaced the handles, so a hub's fields stay with
it and its owners read them through accessors; splitting its data is B1b's or later). Pure: names and placements in, places
and hints out.
  with_its_type  a field goes where its type goes, whatever a rule names for it
  split_hints    a rule sending a field apart from its type: a data-split hint for B1b (b1b-input)
  held_types     the types a hub's fields hold: the hub's data, staying with it, their methods away its owners' traits"""
import re

WHY = "a field goes with its type: a hub's data stays whole in B1a (the owner, 2026-12-18)"


def type_of_field(name):
    """The type unit of a field unit (`file#path/Type#field.`), or None for any other unit."""
    path = name.split('#', 1)[1] if '#' in name else ''
    last = path.rsplit('/', 1)[-1]
    if not name.endswith('.') or name.endswith(').') or '#' not in last or last.startswith('impl#') or last.endswith('#'):
        return None
    return name[:name.rfind('#') + 1]


def with_its_type(name, place):
    """`name`'s place, (crate, why), as `place` gives it, but a field's is its type's."""
    t = type_of_field(name)
    if t is None:
        return place(name)
    return place(t)[0], WHY


def split_hints(names, place):
    """The fields among `names` that `place` (the rules', before a field goes with its type) sends apart from their type:
    (field, type name, the type's crate, the crate named, hint), in order."""
    out = []
    for n in names:
        t = type_of_field(n)
        if t is None:
            continue
        here, wanted = place(t)[0], place(n)[0]
        if wanted != here:
            name = t.rstrip('#').rsplit('/', 1)[-1]
            out.append((n, name, here, wanted, f'field of {name} read by {wanted}'))
    return out


def held_types(field_lines, types):
    """The names in `types` that the fields' declarations (`field_lines`, `name: Type,`) hold, anywhere in their types."""
    held = set()
    for line in field_lines:
        decl = line.split(':', 1)[1] if ':' in line else ''
        held |= {w for w in re.findall(r'\b[A-Z][A-Za-z0-9_]*\b', decl) if w in types}
    return held
