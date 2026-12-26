"""Which type an impl's method belongs to, by the compiler's own occurrence on the impl's header (0.20's design review: 364
type names are given to more than one type, so the nearest reference by simple name can pick another crate's)."""
import re


def impl_header(lines, line, name):
    """The 0-based line of the `impl` block that holds the method at `line` and names `name` (`impl Name`, `impl<T> Name<T>`,
    `impl Trait for Name`), walking back past items nested deeper; None if there is none."""
    if not 0 <= line < len(lines):
        return None
    depth = len(lines[line]) - len(lines[line].lstrip())
    target = re.compile(r'^\s*(?:unsafe\s+)?impl\b(?:<.*?>)?\s*(?:[^{]*?\bfor\s+)?(?:[\w:]+::)?' + re.escape(name) + r'\b')
    for i in range(line - 1, -1, -1):
        s = lines[i]
        if not s.strip():
            continue
        ind = len(s) - len(s.lstrip())
        if ind >= depth:
            continue  # a line of the method's own level or deeper: an earlier item of the block, or a where clause
        if re.match(r'^\s*(?:unsafe\s+)?impl\b', s):
            return i if target.match(s) else None
        if s.strip() in ('{',) or s.strip().startswith(('where', '//')) or s.rstrip().endswith(','):
            continue  # a header's where clause and its opening brace, on lines of their own
        return None
    return None


def resolve_at(candidates, file, header):
    """The one candidate type (symbol -> its reference lines by file) the compiler saw on `header` of `file`; None when no
    candidate or more than one was."""
    seen = [k for k, by_file in candidates.items() if header in by_file.get(file, [])]
    return seen[0] if len(seen) == 1 else None


def header_body(lines, line, starts):
    """For a reference on an impl block's header (`impl Trait for Type {`, its where clause), the start of the first unit in
    that block, which the header goes with; None when `line` is no impl header or the block holds no unit. The headers
    stood outside every unit, so their names were the file's (0.20's design review: `impl Files for Disk` kept naming Disk
    from base once Disk moved)."""
    if not 0 <= line < len(lines):
        return None
    for h in range(line, max(-1, line - 12), -1):
        if re.match(r'^\s*(?:unsafe\s+)?impl\b', lines[h]):
            break
    else:
        return None
    brace = next((i for i in range(h, len(lines)) if '{' in lines[i]), None)
    if brace is None or not h <= line <= brace or lines[brace].rstrip().endswith('}'):
        return None  # not on the header, or a block of nothing (`impl Marker for T {}`)
    ind = len(lines[h]) - len(lines[h].lstrip())
    end = next((i for i in range(brace + 1, len(lines))
                if lines[i].strip().startswith('}') and len(lines[i]) - len(lines[i].lstrip()) <= ind), len(lines))
    inside = [a for a in starts if brace < a < end]
    return min(inside) if inside else None
