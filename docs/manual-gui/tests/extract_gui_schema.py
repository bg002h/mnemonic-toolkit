#!/usr/bin/env python3
"""Extract a JSON inventory of mnemonic-gui's SubcommandSchema entries.

Reads `<MANUAL_GUI_UPSTREAM_ROOT>/src/schema/{mnemonic,md,ms,mk}.rs`
and emits a JSON document with this shape:

    {
      "tabs": {
        "mnemonic": {
          "subcommands": {
            "convert": {
              "flags": [
                {"name": "--from", "kind": "NodeValueComposite", "variants": ["phrase", "entropy", ...]},
                {"name": "--to", "kind": "Dropdown", "variants": ["mainnet", ...]},
                {"name": "--passphrase", "kind": "Text", "variants": []},
                ...
              ],
              "repeating_flags": ["--slot", "--to", ...],
              "has_dropdown_or_composite": true
            },
            ...
          }
        },
        "md": {...}, "ms": {...}, "mk": {...}
      }
    }

The regex-over-source approach is justified by the schema files'
stylized const-decl shape (4 files × ~1000 LOC, no `#[cfg(...)]`
gating, no macro-generated entries). If that ever changes, migrate to
`cargo run --bin extract_gui_schema` using the `syn` crate.

Invocation:

    python3 extract_gui_schema.py --upstream-root ../mnemonic-gui [--out inventory.json]

Reads tag-pinned source IF the upstream-root checkout is at the tag in
docs/manual-gui/pinned-upstream.toml. The lint phase that consumes
this script's output is `tests/lint.sh::gui-schema-coverage`.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path


TAB_FILES = ("mnemonic", "md", "ms", "mk", "mr", "mt", "me")

# Shared `FlagSchema` constants that the manual has no per-command section for.
# The extractor still follows each one (an entry it cannot follow is an error)
# and then leaves it out, by this list and in no other way: a new shared entry
# is documented unless it is added here.
NOT_DOCUMENTED_ENTRIES = frozenset(
    {
        "NO_AUTO_REPAIR_FLAG",
        "ALLOW_ARGV_SECRET_FLAG",
        "ALLOW_COIN_TYPE_MISMATCH_FLAG",
        "ACCEPT_COIN_TYPE_MISMATCH_FLAG",
        "REPLACE_FLAG",
    }
)


def _read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def _collect_named_slices(src: str) -> dict[str, list[str]]:
    """Find every `pub const NAME: &[&str] = &["a", "b", ...];` decl.

    Returns mapping NAME -> [values].
    """
    out: dict[str, list[str]] = {}
    # Scalar string consts (`const NAME: &str = "…";`), so a slice element
    # that names one resolves to its value (F-694: `ms hashlock --kind`
    # lists `HASHLOCK_KIND_ALL`, and without this the variant was dropped).
    scalars = dict(
        re.findall(
            r'const\s+([A-Z][A-Z0-9_]+)\s*:\s*&(?:\'static\s+)?str\s*=\s*"([^"]*)"\s*;',
            src,
        )
    )
    # Match: `const NAME: &[&str] = &[ "v1", "v2", ... ];` (multiline).
    pattern = re.compile(
        r"const\s+([A-Z][A-Z0-9_]+)\s*:\s*&\[&str\]\s*=\s*&\[\s*([^\]]+)\]\s*;",
        re.MULTILINE | re.DOTALL,
    )
    for match in pattern.finditer(src):
        name = match.group(1)
        body = match.group(2)
        # Each element is a "..." literal or the name of a scalar const, in
        # source order. An element naming no known const is a hard error:
        # silently dropping it is how the gap above went unseen.
        values: list[str] = []
        # `//` comments are consumed (and skipped) so their words are not
        # read as const names; a literal is matched first, so a `//` inside
        # one stays part of the value.
        for lit, _comment, ident in re.findall(
            r'"([^"]*)"|(//[^\n]*)|\b([A-Z][A-Z0-9_]+)\b', body
        ):
            if _comment:
                continue
            if ident:
                if ident not in scalars:
                    raise SystemExit(f"slice {name}: element {ident} is not a known &str const")
                values.append(scalars[ident])
            else:
                values.append(lit)
        out[name] = values
    return out


def _collect_subcommands(src: str) -> list[tuple[str, str]]:
    """Find every SubcommandSchema entry. Returns [(name, flag-array-const-name)].

    Matches: `SubcommandSchema { name: "convert", ..., flags: CONVERT_FLAGS, ... }`
    """
    out: list[tuple[str, str]] = []
    # The arrays are top-level static lists like:
    #   pub static SUBCOMMANDS: &[SubcommandSchema] = &[
    #       SubcommandSchema { name: "bundle", ..., flags: BUNDLE_FLAGS, ...},
    #       ...
    #   ];
    pattern = re.compile(
        r'SubcommandSchema\s*\{\s*name:\s*"([^"]+)"[^}]*?flags:\s*([A-Z][A-Z0-9_]+)',
        re.MULTILINE | re.DOTALL,
    )
    for match in pattern.finditer(src):
        out.append((match.group(1), match.group(2)))
    return out


def _mask(src: str) -> str:
    """Blank out comments and the insides of string and char literals.

    The result has the same length as `src`, so brackets, braces and commas
    found in it are Rust syntax and their offsets hold for `src` too.
    """
    def blank(m: re.Match) -> str:
        text = m.group(0)
        if text.startswith("/"):
            return re.sub(r"[^\n]", " ", text)
        if text.startswith("'"):
            # `'"'` holds a quote: the rule below would lengthen it.
            return "'" + " " * (len(text) - 2) + "'"
        head = text.index('"') + 1 if '"' in text else 1
        tail = len(text) - (text.rindex('"') if '"' in text else len(text) - 1)
        return text[:head] + re.sub(r"[^\n]", " ", text[head:-tail]) + text[-tail:]

    return re.sub(
        r'//[^\n]*|/\*.*?\*/|\br(#*)".*?"\1|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\\\'\n])\'',
        blank,
        src,
        flags=re.DOTALL,
    )


def _closing(mask: str, start: int) -> int:
    """Index of the bracket that closes the one at `start`."""
    depth = 0
    for i in range(start, len(mask)):
        if mask[i] in "([{":
            depth += 1
        elif mask[i] in ")]}":
            depth -= 1
            if depth == 0:
                return i
    raise SystemExit(f"unbalanced bracket at offset {start}")


def _split_top_level(src: str) -> list[str]:
    """Split at the commas that no bracket encloses. Comments are removed."""
    mask = _mask(src)
    # Take the comments out (they are blank in the mask, strings keep quotes).
    for m in reversed(list(re.finditer(r'//[^\n]*|/\*.*?\*/', src, re.DOTALL))):
        if not mask[m.start() : m.end()].strip():
            src = src[: m.start()] + " " * len(m.group(0)) + src[m.end() :]
    parts: list[str] = []
    depth = 0
    last = 0
    for i, ch in enumerate(mask):
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif ch == "," and depth == 0:
            parts.append(src[last:i])
            last = i + 1
    parts.append(src[last:])
    return [p.strip() for p in parts if p.strip()]


_PATH_RE = re.compile(r"(?:[A-Za-z_]\w*::)*[A-Z][A-Z0-9_]*\Z")


class _Crate:
    """The GUI crate's constants, found by the path that the source writes.

    A module is a tuple of path segments under `src/` (`("schema", "mk")`).
    """

    def __init__(self, src_dir: Path):
        self.src_dir = src_dir
        self._cache: dict[tuple, str | None] = {}

    def source(self, module: tuple) -> str | None:
        if module not in self._cache:
            base = self.src_dir.joinpath(*module) if module else self.src_dir / "lib"
            found = None
            for path in (base.with_suffix(".rs"), base / "mod.rs"):
                if path.is_file():
                    found = _read(path)
                    break
            self._cache[module] = found
        return self._cache[module]

    def _absolute(self, segments: list[str], module: tuple) -> tuple:
        """The module that the segments of a path name, seen from `module`."""
        if not segments:
            return module
        if segments[0] == "crate":
            return tuple(segments[1:])
        out = module
        rest = list(segments)
        if rest[0] == "self":
            rest = rest[1:]
        while rest and rest[0] == "super":
            out = out[:-1]
            rest = rest[1:]
        return out + tuple(rest)

    def _imports(self, module: tuple) -> list[list[str]]:
        """Every path that the module's `use` lines bring in."""
        out: list[list[str]] = []

        def walk(prefix: list[str], tree: str) -> None:
            brace = tree.find("{")
            if brace < 0:
                out.append(prefix + [s.strip() for s in tree.split("::")])
                return
            head = [s.strip() for s in tree[:brace].split("::") if s.strip()]
            inner = tree[brace + 1 : tree.rindex("}")]
            for part in _split_top_level(inner):
                walk(prefix + head, part)

        mask = _mask(self.source(module) or "")
        for m in re.finditer(r"^(?:pub(?:\([a-z]+\))?\s+)?use\s+([^;]+);", mask, re.MULTILINE):
            walk([], m.group(1))
        return out

    def resolve(self, path: str, module: tuple, pattern: str, seen: frozenset = frozenset()):
        """Find the declaration `pattern` (with `{name}`) that `path` names.

        Returns (match, module) or None. Follows the module's `use` lines.
        """
        segments = path.split("::")
        name = segments[-1]
        target = self._absolute(segments[:-1], module)
        if (target, name) in seen:
            return None
        seen = seen | {(target, name)}
        src = self.source(target)
        if src is not None:
            mask = _mask(src)
            found = re.search(pattern.format(name=re.escape(name)), mask)
            if found:
                return found, target
            for imported in self._imports(target):
                if imported[-1] not in (name, "*"):
                    continue
                full = "::".join(imported[:-1] + [name])
                hit = self.resolve(full, target, pattern, seen)
                if hit:
                    return hit
        return None

    def string(self, expr: str, module: tuple, depth: int = 0) -> str:
        """The value of a flag name: a literal, or a `&str` constant."""
        literal = re.fullmatch(r'"([^"\\]*)"', expr)
        if literal:
            return literal.group(1)
        if _PATH_RE.match(expr) and depth < 8:
            hit = self.resolve(
                expr,
                module,
                r"\bconst\s+{name}\s*:\s*&(?:'static\s+)?str\s*=\s*([^;]+);",
            )
            if hit:
                match, where = hit
                value = self.source(where)[match.start(1) : match.end(1)].strip()
                return self.string(value, where, depth + 1)
        raise SystemExit(
            f"src/{'/'.join(module)}: cannot follow the flag name {expr!r}"
        )

    def flag(self, expr: str, module: tuple, depth: int = 0) -> dict:
        """One FlagSchema: a literal block, or a `FlagSchema` constant."""
        literal = re.match(r"(?:crate::schema::|super::)?FlagSchema\s*\{", expr)
        if literal and expr.endswith("}"):
            return self._block(expr, module, depth)
        if _PATH_RE.match(expr) and depth < 8:
            hit = self.resolve(expr, module, r"\bconst\s+{name}\s*:\s*FlagSchema\s*=\s*")
            if hit:
                match, where = hit
                mask = _mask(self.source(where))
                end = match.end()
                level = 0
                while end < len(mask) and not (mask[end] == ";" and level == 0):
                    level += (mask[end] in "([{") - (mask[end] in ")]}")
                    end += 1
                value = self.source(where)[match.end() : end].strip()
                return self.flag(value, where, depth + 1)
        raise SystemExit(
            f"src/{'/'.join(module)}: cannot follow the flag entry {expr[:80]!r}"
        )

    def _block(self, block: str, module: tuple, depth: int) -> dict:
        fields: dict[str, str] = {}
        base: dict = {}
        for part in _split_top_level(block[block.index("{") + 1 : -1]):
            if part.startswith(".."):
                base = self.flag(part[2:].strip(), module, depth + 1)
                continue
            key, sep, value = part.partition(":")
            if not sep:
                raise SystemExit(
                    f"src/{'/'.join(module)}: cannot read the field {part[:80]!r}"
                )
            fields[key.strip()] = value.strip()
        flag = dict(base)
        if "name" in fields:
            flag["name"] = self.string(fields["name"], module)
        if "name" not in flag:
            raise SystemExit(f"src/{'/'.join(module)}: a flag entry has no name")
        if "kind" in fields:
            flag["kind"], flag["variants"] = _classify_kind(fields["kind"])
        if "repeating" in fields:
            flag["repeating"] = fields["repeating"] == "true"
        return flag


def _collect_flag_array(crate: _Crate, module: tuple, array_name: str) -> list[dict]:
    """Parse a FlagSchema array by name. Returns list of {name, kind, variants, repeating}."""
    hit = crate.resolve(
        array_name, module, r"\bconst\s+{name}\s*:\s*&\[FlagSchema\]\s*=\s*&\["
    )
    if not hit:
        raise SystemExit(f"src/{'/'.join(module)}: flag array {array_name} not found")
    match, where = hit
    mask = _mask(crate.source(where))
    start = match.end() - 1
    body = crate.source(where)[start + 1 : _closing(mask, start)]
    flags: list[dict] = []
    for element in _split_top_level(body):
        found = crate.flag(element, where)
        if element.split("::")[-1] in NOT_DOCUMENTED_ENTRIES:
            continue
        flags.append(
            {
                "name": found["name"],
                "kind": found.get("kind", "Unknown"),
                "variants": list(found.get("variants", [])),
                "repeating": found.get("repeating", False),
            }
        )
    return flags


def _classify_kind(block: str) -> tuple[str, list[str]]:
    """Classify FlagKind and extract variants (for Dropdown / NodeValueComposite /
    TaggedOrIndexed). Returns ("kind", ["v1", "v2", ...]).
    """
    # Source schema uses tuple-struct invocation form for every FlagKind
    # variant: Dropdown(CONST), NodeValueComposite(CONST) /
    # NodeValueComposite(&[...]), TaggedOrIndexed(&[...]). Struct-literal
    # forms (e.g. `NodeValueComposite { nodes: ... }`) are NOT used in the
    # mnemonic-gui source; the earlier P0 regex of that shape never
    # matched, leaving all 6 NodeValueComposite flag-variants empty.
    # Dropdown(CONST)
    m = re.search(r"FlagKind::Dropdown\(\s*([A-Z][A-Z0-9_]+)\s*\)", block)
    if m:
        return ("Dropdown", [m.group(1)])  # caller resolves
    # Inline slices are common on the mr, mt and me tabs.
    m = re.search(r'FlagKind::Dropdown\(\s*&\[([^\]]*)\]\s*,?\s*\)', block)
    if m:
        # Empty strings represent an unset widget, not a value of the flag.
        values = [v for v in re.findall(r'"([^"]*)"|//[^\n]*', m.group(1)) if v]
        return ("Dropdown", values)
    # NodeValueComposite(CONST)
    m = re.search(r"FlagKind::NodeValueComposite\(\s*([A-Z][A-Z0-9_]+)\s*\)", block)
    if m:
        return ("NodeValueComposite", [m.group(1)])  # caller resolves
    # NodeValueComposite(&[...])
    m = re.search(r'FlagKind::NodeValueComposite\(\s*&\[\s*([^\]]+)\]\s*\)', block)
    if m:
        values = re.findall(r'"([^"]*)"', m.group(1))
        return ("NodeValueComposite", values)
    # TaggedOrIndexed(&[...])
    m = re.search(r'FlagKind::TaggedOrIndexed\(\s*&\[\s*([^\]]+)\]\s*\)', block)
    if m:
        values = re.findall(r'"([^"]*)"', m.group(1))
        return ("TaggedOrIndexed", values)
    # Other kinds (Text, Number, Boolean, Path, Range, Timestamp).
    m = re.search(r"FlagKind::([A-Z][A-Za-z]+)", block)
    if m:
        return (m.group(1), [])
    return ("Unknown", [])


def extract(upstream_root: Path) -> dict:
    schema_dir = upstream_root / "src" / "schema"
    if not schema_dir.is_dir():
        raise SystemExit(f"schema dir not found: {schema_dir}")

    # Slices shared by every tab live in mod.rs and reach each tab file
    # through `use super::NAME;` (SEPARATORS since mnemonic-gui v0.65.0).
    # A tab file's own decl of the same name wins.
    mod_rs = schema_dir / "mod.rs"
    shared_slices = _collect_named_slices(_read(mod_rs)) if mod_rs.is_file() else {}

    crate = _Crate(upstream_root / "src")

    out = {"tabs": {}}
    for tab in TAB_FILES:
        rs = schema_dir / f"{tab}.rs"
        if not rs.is_file():
            raise SystemExit(f"schema file not found: {rs}")
        src = _read(rs)
        named_slices = {**shared_slices, **_collect_named_slices(src)}
        subcommands = _collect_subcommands(src)

        tab_entry = {"subcommands": {}}
        for sub_name, flag_array_name in subcommands:
            flags = _collect_flag_array(crate, ("schema", tab), flag_array_name)
            # Resolve named-slice references in variants.
            for flag in flags:
                if flag["kind"] in ("Dropdown", "NodeValueComposite") and flag["variants"]:
                    first = flag["variants"][0]
                    if first in named_slices:
                        flag["variants"] = named_slices[first]
            tab_entry["subcommands"][sub_name] = {
                "flags": flags,
                "has_dropdown_or_composite": any(
                    f["kind"] in ("Dropdown", "NodeValueComposite", "TaggedOrIndexed")
                    for f in flags
                ),
                "repeating_flags": [f["name"] for f in flags if f["repeating"]],
            }
        out["tabs"][tab] = tab_entry
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "--upstream-root",
        type=Path,
        required=True,
        help="Path to mnemonic-gui repo checkout at the pinned tag.",
    )
    ap.add_argument(
        "--out",
        type=Path,
        help="Output path. If unset, JSON is written to stdout.",
    )
    args = ap.parse_args()
    data = extract(args.upstream_root)
    out_str = json.dumps(data, indent=2, sort_keys=True)
    if args.out:
        args.out.write_text(out_str + "\n", encoding="utf-8")
    else:
        sys.stdout.write(out_str + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
