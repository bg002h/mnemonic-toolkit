"""Compare the generated man-page build config and both manual recipes with Cargo.lock."""
from collections import Counter
from pathlib import Path
import re
import sys
import tomllib

packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
sources = {p["source"].split("#")[0] for p in packages if p.get("source", "").startswith("git+")}
expected = Counter()
for source in sources:
    url, rev = source.removeprefix("git+").split("?rev=")
    for field, value in (("git", url), ("rev", rev), ("replace-with", "vendored-sources")):
        expected[f'source."{source}".{field}="{value}"'] += 1


def check(label, lines):
    actual = Counter(re.findall(r'source\."git\+[^"]+"\.[\w-]+="[^"]*"', lines))
    if actual != expected:
        sys.exit(f"{label}: git redirects differ from Cargo.lock. Missing {expected-actual}, extra {actual-expected}")


check("man-pages", Path(sys.argv[1]).read_text())
manual = Path("docs/verify-reproducibility.md").read_text()
recipes = [block for block in manual.split("```")[1::2] if 'source."git+' in block]
if len(recipes) != 2:
    sys.exit("expected two reproducibility recipes with git redirects")
for number, recipe in enumerate(recipes, 1):
    check(f"recipe {number}", recipe)
