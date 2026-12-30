"""The history steps of the program, typed in the shells of a Mac: slips of the hand, and the whole block."""
import os, pty, re, select, shutil, subprocess, sys, tempfile, time, uuid

WORD = "bluemarker"
LINE = "(cd ~/.%s_sessions && rm ./*.history*)"
STAYS = "cd ~/.%s_sessions && rm ./*.history*"
BARE = "cd ~/.%s_sessions && rm *.history*"
OLD = "rm ~/.%s_sessions/*.history*"

def session(shell, home, sid, lines):
    env = {"HOME": home, "TERM": "xterm-256color", "TERM_PROGRAM": "Apple_Terminal",
           "TERM_SESSION_ID": sid, "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LANG": "en_US.UTF-8",
           "SHELL": "/bin/" + shell, "USER": "runner", "LOGNAME": "runner"}
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(home)
        os.execve("/bin/" + shell, ["-" + shell], env)
    out = b""
    def drain(t):
        nonlocal out
        end = time.time() + t
        while time.time() < end:
            if select.select([fd], [], [], 0.1)[0]:
                try:
                    b = os.read(fd, 65536)
                except OSError:
                    return
                if not b:
                    return
                out += b
    drain(3)
    for l in lines:
        ctrl = l and l[0] < " "
        os.write(fd, l.encode() + (b"" if ctrl else b"\r"))
        drain(0.8)
    drain(2)
    try:
        os.close(fd)
    except OSError:
        pass
    os.waitpid(pid, 0)
    return out.decode(errors="replace")

def show(home):
    for root, _, files in os.walk(home):
        for f in files:
            p = os.path.join(root, f)
            data = open(p, "rb").read()
            print("   ", os.path.relpath(p, home), len(data), "bytes, holds the word:", WORD.encode() in data)

CUT = ["\x17" + WORD + "\r", "\x0b"]
SAVE = ["\x0f", "", "\x18"]

OUTSIDE = ["notes.txt", "photo.jpg", "folder/letter.txt", ".profile_x", ".config/tool", "x.history.txt"]
# Names that begin with digits: zsh takes them for numbers of old commands (its command "r").
COPIES = ["4C92675.historynew", "879ED5D2.history"]
RAN = "old-commands-ran"

def fill(home, shell):
    for f in OUTSIDE + [".%s_history" % shell] + [".%s_sessions/%s" % (shell, c) for c in COPIES + ["4C92675.session"]]:
        p = os.path.join(home, f)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w").write("x")

def tries(text):
    """The line, then with one slip: a blank too many, a character missing, a character doubled,
    two neighbours swapped, at every place; at last without both brackets."""
    seen, out = {text}, [text]
    n = len(text)
    more = [text[:i] + " " + text[i:] for i in range(1, n)]
    more += [text[:i] + text[i + 1:] for i in range(n)]
    more += [text[:i] + text[i] + text[i:] for i in range(n)]
    more += [text[:i] + text[i + 1] + text[i] + text[i + 2:] for i in range(n - 1)]
    more += [text.strip("()")]
    for t in more:
        if t not in seen:
            seen.add(t)
            out.append(t)
    return out

def slips(shell, line):
    """Each try typed at the home folder; every question is answered with yes. What is gone
    outside the folder, and is the window still in the home folder afterwards?"""
    home = os.path.realpath(tempfile.mkdtemp())
    env = {"HOME": home, "TERM": "xterm", "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "PS1": "% "}
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(home)
        os.execve("/bin/" + shell, [shell, "-f", "-i"] if shell == "zsh" else [shell, "--norc", "-i"], env)
    def drain(until, t=3):
        out, end = b"", time.time() + t
        while time.time() < end and until not in out:
            if select.select([fd], [], [], 0.05)[0]:
                out += os.read(fd, 65536)
            if b"sure you want" in out and b"[yn]" in out:
                os.write(fd, b"y")
                out = out.replace(b"[yn]", b"")
        return out
    drain(b"% ", 2)
    with open(os.path.join(home, "old"), "w") as f:
        f.write("echo x >> ~/%s\n" % RAN * 1000)
    os.write(fd, b"HISTSIZE=9000\r" + (b"fc -R ~/old" if shell == "zsh" else b"history -r ~/old") + b"\recho load''ed\r")
    drain(b"loaded\r", 5)
    os.remove(os.path.join(home, "old"))
    lost, left, again, moved, open_, unanswered = {}, 0, [], [], [], []
    all_ = tries(line % shell)
    for n, t in enumerate(all_):
        fill(home, shell)
        os.write(fd, b"cd ~\r")
        time.sleep(0.03)
        ask, mark = b"echo do''ne%d:$PWD:\r" % n, b"done%d:/" % n
        os.write(fd, t.encode() + b"\r" + ask)
        out = drain(mark)
        if mark not in out:                      # the question of zsh swallows what was typed ahead
            os.write(fd, ask)
            out = drain(mark)
        if mark not in out:                      # the shell waits for the rest of the line
            open_.append(t)
            os.write(fd, b"\x03")
            time.sleep(0.2)
            os.write(fd, ask)
            out = drain(mark)
        if mark not in out:
            unanswered.append(t)
        else:
            out += drain(b"\r", 0.2)
            if (b"done%d:%s:" % (n, home.encode())) not in out.replace(b"\r\n", b""):
                moved.append(t)
        gone = [f for f in OUTSIDE + [".%s_history" % shell] if not os.path.exists(os.path.join(home, f))]
        kept = [c for c in COPIES if os.path.exists(os.path.join(home, ".%s_sessions" % shell, c))]
        ran = os.path.join(home, RAN)
        if os.path.exists(ran):
            again.append((t, open(ran).read().count("x")))
            os.remove(ran)
        if n == 0:
            print("    as printed: gone outside:", gone, "copies left:", kept, "window moved:", bool(moved))
        left += bool(kept)
        for g in gone:
            lost.setdefault(g, []).append(t)
    os.close(fd); os.waitpid(pid, 0); shutil.rmtree(home, ignore_errors=True)
    print("    %d slips; copies left after %d of them" % (len(all_) - 1, left))
    print("    old commands ran again:", again)
    print("    window elsewhere afterwards: %d, such as %s" % (len(moved), moved[:4]))
    print("    the shell waited for more:", open_)
    print("    no answer at all:", unanswered)
    for g, ts in lost.items():
        print("    lost outside:", g, ts)

def commands(block, shell):
    """The commands of the printed block, as an owner reads them: (label, command)."""
    out, then = [], False
    for l in block.splitlines():
        m = re.match(r"\s+(bash or zsh|fish|macOS, also):\s+(.*)$", l)
        if m:
            out.append((m.group(1), m.group(2)))
        elif then:
            out.append(("macOS, then", l.strip()))
        then = l.rstrip().endswith("Then type:")
    return [(k, c.replace("zsh", shell) if k.startswith("macOS") else c) for k, c in out]

def owner(shell, name, block, rc="", folder="", fish=False):
    """An owner pastes the seed from a file, the program prints the block, and the owner does all
    of it, from the first line to the last, in one new window. `folder`: where the seed file is."""
    home = os.path.realpath(tempfile.mkdtemp())
    main_file = os.path.join(home, ".%s_history" % shell)
    open(main_file, "w").write("echo old\n")
    if rc:
        open(os.path.join(home, ".zshrc" if shell == "zsh" else ".bash_profile"), "w").write(rc + "\n")
    os.makedirs(os.path.join(home, "work"))
    seed = os.path.join(home, folder, "seed.txt")
    open(seed, "w").write(WORD + "\n")
    open(os.path.join(home, "notes.txt"), "w").write("mine\n")
    os.makedirs(os.path.join(home, "bin"))
    prog = os.path.join(home, "bin", "mnemonic")
    open(os.path.join(home, "bin", "block"), "w").write(block)
    open(prog, "w").write("#!/bin/sh\ncat ~/bin/block\n")
    os.chmod(prog, 0o755)
    sid = lambda: str(uuid.uuid4()).upper()
    for _ in range(2):
        session(shell, home, sid(), ["echo hello", "~/bin/mnemonic convert " + WORD, "echo later", "exit"])
    cs = commands(block, shell)
    assert [k for k, _ in cs] == ["bash or zsh", "fish", "macOS, also", "macOS, then"], cs
    lines = ["cd " + folder] if folder else []
    done = False
    for k, c in cs:
        if k == "fish" and not fish:
            continue
        lines.append(c)
        if k == "bash or zsh":
            lines += CUT * 2 + SAVE if rc else ["\x18"]
            done = bool(rc)
        elif k == "macOS, also":
            lines += CUT * (0 if done else open(main_file).read().count(WORD)) + SAVE
    lines += ["rm seed.txt", "exit"]
    print("=====", shell, name)
    print("    typed:", [l for l in lines if l[:1] >= " "])
    out = session(shell, home, sid(), lines)
    session(shell, home, sid(), ["echo next", "exit"])
    holds = []
    for root, _, files in os.walk(home):
        for f in files:
            if WORD.encode() in open(os.path.join(root, f), "rb").read():
                holds.append(os.path.relpath(os.path.join(root, f), home))
    kept = open(main_file).read().split("\n")
    ok = (not holds and not os.path.exists(seed) and os.path.exists(os.path.join(home, "notes.txt"))
          and kept.count("echo hello") == 2 and "echo old" in kept)
    print("    files that hold the secret:", holds, "| seed file gone:", not os.path.exists(seed),
          "| main file:", kept)
    print("    OK" if ok else "    NOT OK, the end of the screen: " + repr(out[-900:]))
    shutil.rmtree(home)
    return ok

OTHERS = ["echo caf\u00e9 \u2013 \u65e5\u672c\u8a9e", "echo plain"]

def letters(shell):
    """Do letters outside ASCII in the other commands outlive an edit with nano?"""
    home = tempfile.mkdtemp()
    p = os.path.join(home, ".%s_history" % shell)
    open(p, "w").write("echo old\n")
    sid = lambda: str(uuid.uuid4()).upper()
    session(shell, home, sid(), OTHERS + ["echo " + WORD, "exit"])
    before = open(p, "rb").read()
    out = session(shell, home, sid(), ["unset HISTFILE", "nano ~/.%s_history" % shell] + CUT + SAVE + ["exit"])
    after = open(p, "rb").read()
    print("=====", shell, "letters"); print("  before:", before); print("  after: ", after)
    print("  the end of the screen:", repr(out[-400:]))
    shutil.rmtree(home)

def main():
    """`mac-shells.py BLOCK`: BLOCK is the block that the program prints on macOS, in a file."""
    block = open(sys.argv[1]).read()
    subprocess.run("sw_vers; /bin/bash --version | head -1; ls -l /usr/bin/nano", shell=True)
    print(block)
    for shell in ["zsh", "bash"]:
        assert dict(commands(block, shell))["macOS, then"] == LINE % shell
        for line in [OLD, BARE, STAYS, LINE]:
            print("=====", shell, line % shell); sys.stdout.flush()
            slips(shell, line)
    good = []
    for shell in ["zsh", "bash"]:
        shared = "setopt SHARE_HISTORY" if shell == "zsh" else "shopt -s histappend"
        good.append(owner(shell, "usual", block))
        good.append(owner(shell, "the seed file in another folder", block, folder="work"))
        good.append(owner(shell, "types the fish line too", block, fish=True))
        good.append(owner(shell, "one shared history", block, rc=shared))
        letters(shell)
    print("the whole block:", good)
    sys.exit(not all(good))
if __name__ == "__main__":
    main()
