#!/usr/bin/env python3
"""Run the signing jobs of the release workflows on this machine.

    python3 -I ci/release-signing.test.py PROGRAM TAG_PREFIX WORKFLOW...

Takes every job of each WORKFLOW that reads MINISIGN_SECRET_KEY and runs its steps in
their order, with their conditions, as each kind of run that can reach it: a release,
a trial, a run without the key or with another key. The key is made here for this test,
in place of the pinned one; `gh` and `sudo` are stand-ins, and nothing leaves the
machine. It checks:

  a release signs its checksums, with the tag in the trusted comment, and uploads them;
  a trial signs a note that names no program, and nothing else, and uploads nothing.

Needs minisign, zip and python3 with yaml. One line per run, `ok` or `FAIL`; exit 0 =
no FAIL. The repositories that sign releases hold the same copy of this file.
"""
import glob, hashlib, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

import yaml

PROGRAM, PREFIX, FILES = sys.argv[1], sys.argv[2], sys.argv[3:]
TAG = PREFIX + "1.2.3"
T = Path(tempfile.mkdtemp())
BIN = T / "bin"
BIN.mkdir()
(BIN / "gh").write_text('#!/bin/sh\necho "gh $*" >> "$GH_LOG"\n')
(BIN / "sudo").write_text("#!/bin/sh\nexit 0\n")
for stub in BIN.iterdir():
    stub.chmod(0o755)
for k in ("k", "other"):
    subprocess.run(["minisign", "-G", "-p", T / f"{k}.pub", "-s", T / f"{k}.sec"],
                   input=b"pw\npw\n", check=True, capture_output=True)
SECRET, OTHER = (T / "k.sec").read_text(), (T / "other.sec").read_text()
PUBLIC = (T / "k.pub").read_text().splitlines()[1]


class Bad(Exception):
    pass


def value(name, ctx):
    if name in ctx:
        return ctx[name]
    # What GitHub leaves empty when it is not there; any other name is a mistake here.
    if re.match(r"(github\.event\.inputs|inputs|steps)\.", name):
        return ""
    raise Bad("no value for " + name)


def evaluate(expr, ctx):
    """A GitHub expression, as far as these jobs use them."""
    py, last = "", 0
    for m in re.finditer(r"'[^']*'|&&|\|\||==|!=|!|[(),]|[A-Za-z_][\w.-]*|\s+", expr):
        if m.start() != last:
            raise Bad("cannot read: " + expr)
        last, t = m.end(), m.group()
        if t in ("&&", "||", "!"):
            py += {"&&": " and ", "||": " or ", "!": " not "}[t]
        elif t in ("startsWith", "always"):
            py += {"startsWith": "str.startswith", "always": "ALWAYS"}[t]
        elif re.match(r"[A-Za-z_]", t):
            py += repr(value(t, ctx))
        else:
            py += t
    if last != len(expr):
        raise Bad("cannot read: " + expr)
    return eval(py.strip(), {"__builtins__": {}, "str": str, "ALWAYS": lambda: True})


def fill(text, ctx):
    def put(m):
        got = evaluate(m.group(1).strip(), ctx)
        return str(got).lower() if isinstance(got, bool) else str(got)
    return re.sub(r"\$\{\{(.*?)\}\}", put, str(text))


def holds(cond, ctx):
    m = re.fullmatch(r"\s*\$\{\{(.*)\}\}\s*", str(cond))
    return bool(evaluate((m.group(1) if m else str(cond)).strip(), ctx))


def hand_over(step, job, ctx, cwd):
    """The files that the build jobs give to the signing job."""
    way = {k: fill(v, ctx) for k, v in step["with"].items()}
    into = cwd / way.get("path", ".")
    into.mkdir(exist_ok=True)
    code = "\n".join(s.get("run", "") for s in job["steps"])
    if way.get("name", "").startswith("musl-"):
        arch = way["name"][len("musl-"):]
        version = "1.2.3" if ctx["github.ref"].startswith("refs/tags/") else "dispatch-0123abc"
        tar = f"{PROGRAM}-{version}-{arch}-linux-musl.tar.gz"
        (into / tar).write_text(MUSL)
        (into / f"SHA256SUMS.{arch}").write_text(f"{sha(MUSL)}  {tar}\n")
        (into / f"PROVENANCE.{arch}.txt").write_text("source_commit x\n")
    elif "pattern" in way:
        version = re.sub("^mnemonic-gui-", "", ctx["github.ref_name"]).replace("/", "-")
        for suffix in re.search(r"for s in (.*); do", code).group(1).split():
            (into / f"{PROGRAM}-{version}-{suffix}").write_text(suffix)
    else:
        for target, ext in re.findall(r'^\s*pack (\S+) .*"(.*)"$', code, re.M):
            (into / f"{PROGRAM}-{target}").mkdir()
            (into / f"{PROGRAM}-{target}" / f"{PROGRAM}-{target}{ext}").write_text(target)


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


MUSL = "a program\n"


def run_job(flow, job, matrix, ctx, cwd):
    """Runs the steps; gives back (all steps passed, output, files kept as an artifact)."""
    ctx = {**ctx, **{"matrix." + k: fill(v, ctx) if "needs." not in str(v) else sha(MUSL)
                     for k, v in matrix.items()}}
    kept, log, passed = [], "", True
    for step in job["steps"]:
        cond = step.get("if", "always()")
        if not (passed or "always()" in str(step.get("if", ""))) or not holds(cond, ctx):
            continue
        uses = step.get("uses", "").split("@")[0]
        if uses == "actions/download-artifact":
            hand_over(step, job, ctx, cwd)
        elif uses == "actions/upload-artifact":
            found = [p for line in fill(step["with"]["path"], ctx).split() for p in glob.glob(str(cwd / line))]
            passed = passed and bool(found)
            kept += found
        elif uses == "actions/attest-build-provenance":
            with open(T / "gh.log", "a") as f:
                f.write("attest\n")
        elif uses not in ("", "actions/checkout"):
            raise Bad("an action that this test does not know: " + uses)
        if "run" not in step:
            continue
        out = T / "out"
        out.write_text("")
        env = {"PATH": f"{BIN}:{os.environ['PATH']}", "HOME": str(T), "TMPDIR": str(T), "GH_LOG": str(T / "gh.log"),
               "GITHUB_OUTPUT": str(out), "GITHUB_REF_NAME": ctx["github.ref_name"], "GITHUB_SHA": "0123abc"}
        for part in (flow, job, step):
            env.update({k: fill(v, ctx) for k, v in (part.get("env") or {}).items()})
        p = subprocess.run(["bash", "-e", "-c", fill(step["run"], ctx)], env=env, text=True, stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT, cwd=cwd / fill(step.get("working-directory", "."), ctx))
        log += p.stdout
        passed = passed and p.returncode == 0
        for line in out.read_text().splitlines():
            k, _, v = line.partition("=")
            ctx[f"steps.{step.get('id')}.outputs.{k}"] = v
    return passed, log, kept


def verdict(kind, passed, kept, calls, cwd):
    """The first thing that is wrong, or an empty string."""
    signed = sorted(cwd.rglob("*.minisig"))
    if kind in ("release without the key", "release with another key"):
        return "" if not passed and not calls else "it did not stop before anything was published"
    if not passed:
        return "a step failed"
    if kind == "trial without the key":
        return "" if not signed and not kept and not calls else "it signed, kept or uploaded something"
    if len(signed) != 1:
        return f"{len(signed)} files are signed"
    sig, name = signed[0], signed[0].name[: -len(".minisig")]
    comment = sig.read_text().splitlines()[2]
    if subprocess.run(["minisign", "-Vm", sig.with_name(name), "-P", PUBLIC], capture_output=True).returncode:
        return "the signature does not hold"
    if kind == "release":
        if not name.startswith("SHA256SUMS") or comment != f"trusted comment: {PROGRAM} {TAG} {name}":
            return f"signed {name} with '{comment}'"
        files = [name, sig.name] + [p.name for p in sig.parent.glob(PROGRAM + "-*") if p.is_file()]
        sent = [w.rsplit("/", 1)[-1] for w in calls.split()]
        if kept or TAG not in sent or len(files) < 3 or not set(files) <= set(sent):
            return "a file is not uploaded to the release"
        return ""
    if not name.startswith("REHEARSAL.") or comment != f"trusted comment: {PROGRAM} REHEARSAL, not a release":
        return f"signed {name} with '{comment}'"
    if re.search(r"[0-9a-f]{64}|\.tar|\.zip|SHA256SUMS", sig.with_name(name).read_text()):
        return "the note names a program or a checksum"
    if sorted(kept) != [str(sig.with_name(name)), str(sig)]:
        return "it keeps something else than the note and its signature"
    return "a trial called " + calls if calls else ""


sign = {str(p) for p in Path(".github/workflows").glob("*.y*ml") if "secrets.MINISIGN_SECRET_KEY" in p.read_text()}
if set(FILES) != sign:
    sys.exit(f"FAIL these workflows sign, and these are what to name: {' '.join(sorted(sign))}")
failed = False
for file in FILES:
    text = Path(file).read_text()
    pins = set(re.findall(r"RW[A-Za-z0-9+/]{54}", text))
    flow = yaml.safe_load(re.sub(r"RW[A-Za-z0-9+/]{54}", lambda _: PUBLIC, text))
    inputs = flow[True]["workflow_dispatch"]["inputs"]
    jobs = {n: j for n, j in flow["jobs"].items() if "secrets.MINISIGN_SECRET_KEY" in str(j)}
    if len(pins) != 1 or not jobs:
        print(f"FAIL {file}: {len(pins)} pinned keys, {len(jobs)} jobs that sign")
        failed = True
        continue
    on_tag = {"github.ref": "refs/tags/" + TAG, "github.ref_name": TAG}
    on_branch = {"github.ref": "refs/heads/a/b", "github.ref_name": "a/b"} if "sign_dry_run" not in inputs \
        else {"github.ref": "refs/heads/main", "github.ref_name": "main"}
    push, hand = {"github.event_name": "push"}, {"github.event_name": "workflow_dispatch"}
    runs = [("release", "a pushed tag", {**push, **on_tag}), ("release", "by hand, from the tag", {**hand, **on_tag}),
            ("release without the key", "a pushed tag", {**push, **on_tag}),
            ("release with another key", "a pushed tag", {**push, **on_tag})]
    dry = {}
    if "sign_dry_run" in inputs:
        dry = {"github.event.inputs.sign_dry_run": "true"}
        back = {"github.event.inputs.tag": TAG}
        runs += [("release", "by hand, with the tag as input", {**hand, **on_branch, **back}),
                 ("release without the key", "by hand, with the tag as input", {**hand, **on_branch, **back}),
                 ("trial", "from the tag", {**hand, **on_tag, **dry}),
                 ("trial", "with the tag as input", {**hand, **on_branch, **back, **dry}),
                 ("no signing", "by hand, no input", {**hand, **on_branch})]
    other_tag = {"github.ref": "refs/tags/other-v1.2.3", "github.ref_name": "other-v1.2.3"}
    runs += [("trial", "from a branch", {**hand, **on_branch, **dry}),
             ("trial", "from another tag", {**hand, **other_tag, **dry}),
             ("trial without the key", "from a branch", {**hand, **on_branch, **dry})]
    for name, job in jobs.items():
        for matrix in job.get("strategy", {}).get("matrix", {}).get("include", [{}]):
            for kind, how, ctx in runs:
                ctx = {"github.token": "t", "github.repository": "o/r", "github.server_url": "https://example.invalid",
                       "github.run_id": "1", "secrets.MINISIGN_SECRET_KEY_PASSWORD": "pw",
                       "secrets.MINISIGN_SECRET_KEY": "" if kind.endswith("without the key") else
                       OTHER if kind.endswith("another key") else SECRET, **ctx}
                cwd = T / "work"
                shutil.rmtree(cwd, ignore_errors=True)
                cwd.mkdir()
                (T / "gh.log").write_text("")
                log = ""
                try:
                    if holds(job["if"], ctx) != (kind != "no signing"):
                        wrong = "the job runs" if kind == "no signing" else "the job does not run"
                    elif kind == "no signing":
                        wrong = ""
                    else:
                        passed, log, kept = run_job(flow, job, matrix, ctx, cwd)
                        wrong = verdict(kind, passed, kept, (T / "gh.log").read_text(), cwd)
                except Bad as e:
                    wrong = str(e)
                label = " ".join([Path(file).name, name, matrix.get("arch", ""), "-", kind + ",", how]).replace("  ", " ")
                print(f"FAIL {label}: {wrong}\n{log[-2000:]}" if wrong else f"ok   {label}")
                failed = failed or bool(wrong)
shutil.rmtree(T)
sys.exit(failed)
