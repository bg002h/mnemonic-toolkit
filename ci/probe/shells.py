"""Print what the shells of the runner do at start and at exit, in an empty HOME."""
import os, pty, select, shutil, subprocess, sys, tempfile, time, uuid

WORD = "bluemarker"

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
    lines += ["rm ~/.%s_sessions/*.history*" % shell, "exit"]
    out = session(shell, home, sid(), lines)
    print("the end of the screen:", repr(out[-300:]))
    session(shell, home, sid(), ["echo next", "exit"])
    print("=====", shell, name, "after"); show(home)
    print("main file:", open(os.path.join(home, ".%s_history" % shell)).read().split("\n"))
    shutil.rmtree(home)

def main():
    subprocess.run("sw_vers", shell=True)
    for shell in ["zsh", "bash"]:
        case(shell, "usual", "", True)
        case(shell, "without the first line", "", False)
        case(shell, "one shared history", "setopt SHARE_HISTORY" if shell == "zsh" else "shopt -s histappend", True)
main()
