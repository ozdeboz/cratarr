"""What a method placed away from its type is (decision 0115; the owner, 2026-12-14, by question, from 0.20's design review:
a lift by where it is placed, never by words in its reason). Pure: the crate it is placed in and its reason in, a kind out:
  lift   placed at the top (app, api, server): becomes a free function there
  other  anywhere else: a verdict of its own (methods_check makes a type's many such methods a hub's)"""
TOP = ('app', 'api', 'server')


def kind(crate, why):
    """`lift` when placed at the top (`app^` is the top too), else `other`; the reason plays no part."""
    return 'lift' if crate.rstrip('^') in TOP else 'other'


def private_called(lo, hi, others):
    """The private methods of its type a method away calls, left with the type: `others` its type's other methods, each
    (name, public, placed with the type, the lines of the method's file that name it); the method spans lines lo..hi."""
    return sorted({n for n, public, with_type, lines in others if not public and with_type and any(lo <= l <= hi for l in lines)})
