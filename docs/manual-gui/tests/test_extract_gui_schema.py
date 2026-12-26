#!/usr/bin/env python3
"""Tests of extract_gui_schema.py: flag names that the GUI writes as constants.

The extractor reads the GUI's Rust source as text. A flag name or a flag entry
that it cannot follow must stop it; it must never drop a flag without a word.
Run: python3 -m unittest discover -s docs/manual-gui/tests -p 'test_*.py'
"""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import extract_gui_schema as ex  # noqa: E402


INVOCATION = """
pub const UNTIED: &str = "--untied";
pub const TIE: &str = "--accept-tie-mismatch";
pub const ALIAS: &str = crate::form::invocation::UNTIED;
"""

MOD_RS = """
pub(crate) const TIE_FLAG: FlagSchema = FlagSchema {
    name: crate::form::invocation::TIE,
    kind: FlagKind::Boolean,
    help: "a brace { and a comma , and a bracket ]; in the text",
};
"""


def extract_with(flags_body: str, extra: str = "", array: str = "A_FLAGS") -> dict:
    """Run the extractor on a small schema tree whose mnemonic tab has one verb."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        schema = root / "src" / "schema"
        schema.mkdir(parents=True)
        (root / "src" / "form").mkdir()
        (root / "src" / "form" / "invocation.rs").write_text(INVOCATION)
        (schema / "mod.rs").write_text(MOD_RS)
        for tab in ex.TAB_FILES:
            (schema / f"{tab}.rs").write_text("")
        (schema / "mnemonic.rs").write_text(
            extra
            + f"const A_FLAGS: &[FlagSchema] = &[{flags_body}];\n"
            + "pub static SUBCOMMANDS: &[SubcommandSchema] = &[SubcommandSchema {\n"
            + f'    name: "a", flags: {array},\n'
            + "}];\n"
        )
        return ex.extract(root)


def names(data: dict) -> list:
    return [f["name"] for f in data["tabs"]["mnemonic"]["subcommands"]["a"]["flags"]]


class ConstantNames(unittest.TestCase):
    def test_name_that_is_a_path_to_a_constant(self):
        data = extract_with(
            "FlagSchema { name: crate::form::invocation::UNTIED, kind: FlagKind::Boolean },"
        )
        self.assertEqual(names(data), ["--untied"])

    def test_name_that_is_an_alias_of_a_constant(self):
        data = extract_with(
            "FlagSchema { name: crate::form::invocation::ALIAS, kind: FlagKind::Boolean },"
        )
        self.assertEqual(names(data), ["--untied"])

    def test_entry_that_is_a_named_flag_of_another_module(self):
        data = extract_with(
            '// a comment, with a comma\n crate::schema::TIE_FLAG,\n'
            ' FlagSchema { name: "--b", kind: FlagKind::Text },'
        )
        self.assertEqual(names(data), ["--accept-tie-mismatch", "--b"])

    def test_entry_that_takes_its_name_from_a_base(self):
        data = extract_with(
            "LOCAL,",
            extra=(
                "const LOCAL: FlagSchema = FlagSchema {\n"
                "    global: false,\n"
                "    ..super::TIE_FLAG\n"
                "};\n"
            ),
        )
        self.assertEqual(names(data), ["--accept-tie-mismatch"])
        flag = data["tabs"]["mnemonic"]["subcommands"]["a"]["flags"][0]
        self.assertEqual(flag["kind"], "Boolean")

    def test_entry_on_the_list_of_undocumented_entries_is_left_out(self):
        data = extract_with(
            'REPLACE_FLAG, FlagSchema { name: "--b", kind: FlagKind::Text },',
            extra='const REPLACE_FLAG: FlagSchema = FlagSchema { name: "--replace" };\n',
        )
        self.assertEqual(names(data), ["--b"])


    def test_constant_declared_after_a_quote_char_literal(self):
        data = extract_with(
            "FlagSchema { name: LATE, kind: FlagKind::Boolean },",
            extra='const Q: char = \'"\';\nconst LATE: &str = "--late";\n',
        )
        self.assertEqual(names(data), ["--late"])


class NothingIsDroppedInSilence(unittest.TestCase):
    def assert_stops(self, word: str, *args, **kwargs):
        with self.assertRaises(SystemExit) as caught:
            extract_with(*args, **kwargs)
        self.assertIn(word, str(caught.exception))

    def test_unknown_name_constant(self):
        self.assert_stops(
            "NOWHERE",
            "FlagSchema { name: crate::form::invocation::NOWHERE, kind: FlagKind::Text },",
        )

    def test_name_that_is_not_a_literal_or_a_constant(self):
        self.assert_stops(
            "concat",
            'FlagSchema { name: concat!("--", "x"), kind: FlagKind::Text },',
        )

    def test_unknown_entry(self):
        self.assert_stops("MISSING_FLAG", "MISSING_FLAG,")

    def test_entry_on_the_list_must_still_be_found(self):
        self.assert_stops("REPLACE_FLAG", "REPLACE_FLAG,")

    def test_missing_flag_array(self):
        self.assert_stops("B_FLAGS", "", array="B_FLAGS")


if __name__ == "__main__":
    unittest.main()
