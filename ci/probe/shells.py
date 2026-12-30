"""Print what the shells of the runner do at start and at exit, in an empty HOME."""
import os, pty, select, shutil, subprocess, sys, tempfile, time, uuid

WORD = "bluemarker"
LINE = "cd ~/.%s_sessions && rm ./*.history*"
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

def case(shell, name, rc, first):
    """Two windows with the word in each; a third, where the printed commands are typed; a fourth."""
    home = tempfile.mkdtemp()
    open(os.path.join(home, ".%s_history" % shell), "w").write("echo old\n")
    if rc:
        open(os.path.join(home, ".zshrc" if shell == "zsh" else ".bash_profile"), "w").write(rc + "\n")
    sid = lambda: str(uuid.uuid4()).upper()
    for _ in range(2):
        session(shell, home, sid(), ["echo hello", f"echo {WORD}", "echo later", "exit"])
    print("=====", shell, name, "before"); show(home)
    lines = []
    if first:
        lines += ["f=$HISTFILE; unset HISTFILE; nano \"$f\""]
        # Cut where the word is; where it is not, the search says so and one line is cut in vain.
        lines += (CUT * 2 + SAVE) if rc else ["\x18"]
    lines += ["nano ~/.%s_history" % shell]
    n = open(os.path.join(home, ".%s_history" % shell)).read().count(WORD)
    lines += CUT * (0 if first and rc else n) + SAVE
    lines += [LINE % shell, "exit"]
    out = session(shell, home, sid(), lines)
    print("the end of the screen:", repr(out[-300:]))
    session(shell, home, sid(), ["echo next", "exit"])
    print("=====", shell, name, "after"); show(home)
    print("main file:", open(os.path.join(home, ".%s_history" % shell)).read().split("\n"))
    shutil.rmtree(home)

OUTSIDE = ["notes.txt", "photo.jpg", "folder/letter.txt", ".profile_x", ".config/tool", "x.history.txt"]
# Names that begin with digits: zsh takes them for numbers of old commands (its command "r").
COPIES = ["4C92675.historynew", "879ED5D2.history"]
RAN = "old-commands-ran"

def fill(home, shell):
    for f in OUTSIDE + [".%s_history" % shell] + [".%s_sessions/%s" % (shell, c) for c in COPIES + ["4C92675.session"]]:
        p = os.path.join(home, f)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w").write("x")

def slips(shell, line):
    """The line with one blank too many, or one character left out, at every place, typed at
    the home folder; every question is answered with yes. What is gone outside the folder?"""
    home = tempfile.mkdtemp()
    env = {"HOME": home, "TERM": "xterm", "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "PS1": "% "}
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(home)
        os.execve("/bin/" + shell, [shell, "-f", "-i"] if shell == "zsh" else [shell, "--norc", "-i"], env)
    def drain(until, t=4):
        out, end = b"", time.time() + t
        while time.time() < end and until not in out:
            if select.select([fd], [], [], 0.05)[0]:
                out += os.read(fd, 65536)
            if b"sure you want" in out and b"[yn]" in out:
                os.write(fd, b"y")
                out = out.replace(b"[yn]", b"")
        return out
    text = line % shell
    tries = [("as printed", text)]
    tries += [("blank at %d" % i, text[:i] + " " + text[i:]) for i in range(1, len(text)) if " " not in text[i - 1:i + 1]]
    tries += [("without %d" % i, text[:i] + text[i + 1:]) for i in range(len(text))]
    drain(b"% ", 2)
    with open(os.path.join(home, "old"), "w") as f:
        f.write("echo x >> ~/%s\n" % RAN * 1000)
    os.write(fd, b"HISTSIZE=5000\r" + (b"fc -R ~/old" if shell == "zsh" else b"history -r ~/old") + b"\recho load''ed\r")
    drain(b"loaded\r", 5)
    os.remove(os.path.join(home, "old"))
    lost, left, again = {}, 0, []
    for n, (kind, t) in enumerate(tries):
        fill(home, shell)
        os.write(fd, b"cd ~\r"); time.sleep(0.03)
        os.write(fd, t.encode() + b"\r")
        os.write(fd, b"echo do''ne%d\r" % n)
        out = drain(b"done%d\r" % n)
        if b"done%d" % n not in out:
            print("    no answer:", kind, repr(t), out[-200:]); os.write(fd, b"\x03")
        gone = [f for f in OUTSIDE + [".%s_history" % shell] if not os.path.exists(os.path.join(home, f))]
        kept = [c for c in COPIES if os.path.exists(os.path.join(home, ".%s_sessions" % shell, c))]
        ran = os.path.join(home, RAN)
        if os.path.exists(ran):
            again.append((t, open(ran).read().count("x")))
            os.remove(ran)
        if n == 0:
            print("    as printed: gone outside:", gone, "copies left:", kept)
        left += bool(kept)
        for g in gone:
            lost.setdefault(g, []).append(t)
    os.close(fd); os.waitpid(pid, 0); shutil.rmtree(home, ignore_errors=True)
    print("    %d slips; copies left after %d of them; lost outside:" % (len(tries) - 1, left))
    print("        old commands that ran again:", again)
    for g, ts in lost.items():
        print("       ", g, ts)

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
    subprocess.run("sw_vers; ls -l /usr/bin/nano /usr/bin/pico; locale -a | grep -i en_US", shell=True)
    for shell in ["zsh", "bash"]:
        for line in [OLD, BARE, LINE]:
            print("=====", shell, line % shell); sys.stdout.flush()
            slips(shell, line)
    for shell in ["zsh", "bash"]:
        case(shell, "usual", "", True)
        case(shell, "without the first line", "", False)
        case(shell, "one shared history", "setopt SHARE_HISTORY" if shell == "zsh" else "shopt -s histappend", True)
        letters(shell)
if __name__ == "__main__":
    main()
