"""Audit direct Rust module references. No Cargo, network or generated files needed."""

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CATEGORIES = {"production_wired", "test_only", "foundation_needed", "duplicate", "removable"}
OPS = re.compile(r"\b\w+_ops\b")
PUBLIC = re.compile(r"\bpub\s+(?:(?:async|unsafe|const|extern)\s+)*"
                    r"(?:fn|struct|enum|trait|type|const)\s+(\w+)")
# Retain offsets (including #[path] values in the original text). A lifetime
# such as 'a must not start a character literal spanning the next delimiter.
LEX = re.compile(
    r'//[^\n]*|/\*|\b[bc]?r(?P<hash>#*)"(?s:.*?)"(?P=hash)'
    r'|"(?:[^"\\]|\\.)*"'
    r"|b?'(?:[^'\\\n]|\\(?:u\{[\da-fA-F_]+\}|x[\da-fA-F]{2}|.))'"
)
BLOCK = re.compile(r"/\*|\*/")
MOD = re.compile(r"\b(?:(pub)\s+)?mod\s+(\w+)\s*([;{])")
PATH = re.compile(r'#\s*\[\s*path\s*=\s*"([^"]+)"\s*\]')
FOLLOWING_ATTRS = re.compile(r"(?:\s*#\s*\[[^\]]*\])*\s*")
INCLUDE = re.compile(r'\binclude!\s*\(\s*"([^"]+)"\s*\)')
REEXPORT = re.compile(r"\bpub\s+use\b[^;]*;")
ATTRIBUTE = re.compile(r"#\s*(!?)\s*\[\s*(cfg\s*\(|test\s*\])")
DELIMITER = re.compile(r"[{}()\[\];]")
BRACKETS = {"(": ")", "[": "]", "{": "}"}
STATEMENT = re.compile(r"\s*(?:#\s*\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?"
                       r"(?:use|static|let|type|const(?!\s+fn))\b")


def strip_literals(source):
    """Mask strings, characters and nested comments, returning comments separately."""
    parts, comments = [], []
    pos = 0
    while match := LEX.search(source, pos):
        end = match.end()
        if match[0] == "/*":
            depth = 1
            for token in BLOCK.finditer(source, end):
                depth += 1 if token[0] == "/*" else -1
                if not depth:
                    end = token.end()
                    break
            else:
                raise ValueError("unterminated block comment")
        if match[0].startswith("/"):
            comments.append(source[match.start():end])
        parts.extend((source[pos:match.start()], " " * (end - match.start())))
        pos = end
    return "".join(parts) + source[pos:], comments


def item_end(code, start):
    """Consume one attributed item, including stacked attributes and nested blocks."""
    stack = []
    # A grouped use or const initializer can have braces before its semicolon.
    statement = STATEMENT.match(code, start)
    for token in DELIMITER.finditer(code, start):
        ch = token[0]
        if ch in BRACKETS:
            stack.append(BRACKETS[ch])
        elif ch == ";":
            if not stack:
                return token.end()
        elif not stack:
            return token.start()
        else:
            stack.pop()
            if not stack and ch == "}" and not statement:
                return token.end()
    return len(code)


def requires_test(expr):
    """True when this cfg cannot hold with test=false. Other flags are unknown."""
    def possible(value):
        if value == "test":
            return {False}
        group = re.fullmatch(r"(all|any|not)\((.*)\)", value)
        if not group:
            return {True, False}
        op, args = group.groups()
        depth = start = 0
        children = []
        for i, ch in enumerate(args + ","):
            depth += (ch == "(") - (ch == ")")
            if not depth and ch == ",":
                if i > start:
                    children.append(possible(args[start:i]))
                start = i + 1
        if op == "not":
            return {not b for b in children[0]}
        combine = all if op == "all" else any
        return {combine(map(min, children)), combine(map(max, children))}

    return True not in possible(re.sub(r"\s+", "", expr).rstrip(","))


def block_end(code, pos):
    """Return the end of the enclosing block (before its unmatched '}'), or EOF."""
    depth = 0
    for index in range(pos, len(code)):
        if code[index] == "{":
            depth += 1
        elif code[index] == "}":
            if depth == 0:
                return index
            depth -= 1
    return len(code)


def split_tests(code):
    """Return offset-preserving production and unit-test views of masked Rust."""
    production, tests = [], []
    pos = 0
    for attr in ATTRIBUTE.finditer(code):
        if attr.start() < pos:
            continue
        end = code.index("]", attr.end() - 1) + 1
        if attr[2].startswith("cfg"):
            expr = code[attr.end():code.rindex(")", attr.end(), end)]
            if not requires_test(expr):
                continue
        start = attr.start()
        end = block_end(code, end) if attr[1] else item_end(code, end)
        production.extend((code[pos:start], " " * (end - start)))
        tests.extend((" " * (start - pos), code[start:end]))
        pos = end
    return "".join(production) + code[pos:], "".join(tests) + " " * (len(code) - pos)


def children(path, source, code):
    """Yield declaration offsets and files before splitting stacked attributes."""
    base = path.parent
    if path.stem not in ("lib", "main", "mod"):
        base /= path.stem
    overrides = {}
    for attr in PATH.finditer(source):
        if code[attr.start()] == "#":
            following = FOLLOWING_ATTRS.match(code, attr.end())
            overrides[following.end()] = attr[1]
    for include in INCLUDE.finditer(source):
        if code[include.start()] == "i":
            yield include.start(), (path.parent / include[1]).resolve()
    inline = []
    for decl in MOD.finditer(code):
        while inline and decl.start() >= inline[-1][0]:
            inline.pop()
        directory = inline[-1][1] if inline else base
        if decl[3] == "{":
            inline.append((item_end(code, decl.start()), directory / decl[2]))
            continue
        if decl.start() in overrides:
            parent = directory if inline else path.parent
            yield decl.start(), (parent / overrides[decl.start()]).resolve()
        else:
            yield decl.start(), directory / (decl[2] + ".rs")
            yield decl.start(), directory / decl[2] / "mod.rs"


def audit(root=ROOT):
    root = root.resolve()
    modules = {p.stem: p for p in sorted((root / "src").glob("*_ops.rs"), key=str)}
    rows = {name: dict(module=name, pub_mod=[], pub_use=[], prod_refs=[], unit_refs=[],
                       integration_refs=[], bench_refs=[], example_refs=[]) for name in modules}
    edges = defaultdict(set)
    test_files = set()
    views = {}
    for path in sorted((root / "src").rglob("*.rs"), key=Path.as_posix):
        source = path.read_text(encoding="utf-8")
        is_module = path == modules.get(path.stem)
        if not is_module and not any(s in source for s in ("_ops", "mod", "include!")):
            continue
        code, comments = strip_literals(source)
        prod, unit = split_tests(code)
        for offset, child in children(path, source, code):
            if unit[offset] != " ":
                test_files.add(child)
            else:
                edges[path].add(child)
        if "_ops" in code:
            views[path] = prod, unit
        if is_module:
            rows[path.stem].update(
                lines=len(source.splitlines()), public_items=len(PUBLIC.findall(prod)),
                card_ids=sorted(set(re.findall(r"[A-E][0-9]{3}(?![0-9])", "\n".join(comments)))),
            )

    # Propagate #[cfg(test)] through test module subtrees.
    todo = list(test_files)
    while todo:
        for child in edges[todo.pop()] - test_files:
            test_files.add(child)
            todo.append(child)

    def record(path, code, key):
        filename = path.relative_to(root).as_posix()
        if key == "prod_refs":
            declarations = {m[2] for m in MOD.finditer(code) if m[1]}
            for name in declarations & rows.keys():
                rows[name]["pub_mod"].append(filename)
            exports = set(OPS.findall(" ".join(REEXPORT.findall(code))))
            for name in exports & rows.keys():
                rows[name]["pub_use"].append(filename)
            code = REEXPORT.sub(" ", code)
        for name in set(OPS.findall(MOD.sub(" ", code))) & rows.keys():
            if path != modules[name]:
                rows[name][key].append(filename)

    for path, (prod, unit) in views.items():
        if path in test_files:
            record(path, prod + " " + unit, "unit_refs")
        else:
            record(path, prod, "prod_refs")
            record(path, unit, "unit_refs")
    for directory, key in (
        ("tests", "integration_refs"),
        ("benches", "bench_refs"),
        ("examples", "example_refs"),
    ):
        for path in sorted((root / directory).rglob("*.rs"), key=Path.as_posix):
            source = path.read_text(encoding="utf-8")
            if "_ops" in source:
                record(path, strip_literals(source)[0], key)
    return list(rows.values())


def check_ledger(path, rows):
    expected = {row["module"]: row for row in rows}
    seen = {}
    errors = []
    in_table = False
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.lstrip().startswith("|"):
            in_table = False
            continue
        cells = [s.strip().strip("`") for s in line.strip().strip("|").split("|")]
        if cells[:2] == ["module", "category"]:
            in_table = True
            continue
        if not in_table or re.fullmatch(r":?-+:?", cells[0]):
            continue
        name = cells[0].removeprefix("src/").removesuffix(".rs")
        if len(cells) != 8:
            errors.append(f"{name}: expected 8 columns")
            continue
        category = cells[1]
        if name in seen:
            errors.append(f"{name}: duplicate row")
        seen[name] = category
        if name not in expected:
            errors.append(f"{name}: stale module")
            continue
        if category not in CATEGORIES:
            errors.append(f"{name}: invalid category {category}")
        row = expected[name]
        if row["prod_refs"] and category != "production_wired":
            errors.append(f"{name}: {category} has production references {row['prod_refs']}")
        if not row["prod_refs"] and category == "production_wired":
            errors.append(f"{name}: no production references")
        if category == "test_only" and not (row["unit_refs"] or row["integration_refs"]):
            errors.append(f"{name}: no test references")
    for name in sorted(expected.keys() - seen.keys()):
        errors.append(f"{name}: missing module")
    return errors, Counter(seen.values())


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    output = parser.add_mutually_exclusive_group()
    output.add_argument("--json", action="store_true", help="emit all module records")
    output.add_argument("--summary", action="store_true", help="print aggregate counts")
    parser.add_argument("--check-ledger", type=Path, metavar="PATH")
    args = parser.parse_args(argv)
    rows = audit()
    if args.check_ledger:
        errors, counts = check_ledger(args.check_ledger, rows)
        if errors:
            print("\n".join(errors), file=sys.stderr)
            return 1
        if not args.json:
            print(f"OK: {len(rows)} modules", *(
                f"{key}={counts[key]}" for key in sorted(CATEGORIES)))
    if args.json:
        print(json.dumps(rows, indent=2, sort_keys=True))
    elif args.summary:
        wired = sum(bool(r["prod_refs"]) for r in rows)
        print(f"modules={len(rows)} production_wired={wired} unwired={len(rows)-wired}",
              f"lines={sum(r['lines'] for r in rows)}")
        print(*(f"{k}={sum(bool(r[k]) for r in rows)}" for k in
                ("pub_mod", "pub_use", "unit_refs", "integration_refs", "bench_refs", "example_refs")))
    elif not args.check_ledger:
        for row in rows:
            print(row["module"], " ".join(f"{k}={v}" for k, v in row.items() if k != "module"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
