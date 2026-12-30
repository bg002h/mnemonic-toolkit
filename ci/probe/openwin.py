"""The window where the word was typed stays open while the steps are done in another one."""
import os, pty, select, shutil, subprocess, sys, tempfile, time, uuid
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from shells import WORD, LINE, CUT, SAVE, commands

class Window:
    def __init__(self, shell, home):
        env = {"HOME": home, "TERM": "xterm-256color", "TERM_PROGRAM": "Apple_Terminal",
               "TERM_SESSION_ID": str(uuid.uuid4()).upper(), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
               "LANG": "en_US.UTF-8", "SHELL": "/bin/" + shell, "USER": "runner", "LOGNAME": "runner"}
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(home)
            os.execve("/bin/" + shell, ["-" + shell], env)
        self.drain(3)
    def drain(self, t):
        end = time.time() + t
        while time.time() < end:
            if select.select([self.fd], [], [], 0.1)[0]:
                try:
                    if not os.read(self.fd, 65536):
                        return
                except OSError:
                    return
    def type(self, *lines):
        for l in lines:
            os.write(self.fd, l.encode() + (b"" if l and l[0] < " " else b"\r"))
            self.drain(0.8)
    def leave(self, how):
        if how == "exit":
            os.write(self.fd, b"exit\r")
            self.drain(3)
        os.close(self.fd)          # what the red button does: the shell gets a hangup
        os.waitpid(self.pid, 0)

def holds(home):
    out = []
    for root, _, files in os.walk(home):
        for f in files:
            if WORD.encode() in open(os.path.join(root, f), "rb").read():
                out.append(os.path.relpath(os.path.join(root, f), home).split("/")[0])
    return sorted(set(out))

def steps(w, shell, home, block):
    main_file = os.path.join(home, ".%s_history" % shell)
    for k, c in commands(block, shell):
        if k == "fish":
            continue
        w.type(c)
        if k == "bash or zsh":
            w.type("\x18")
        elif k == "macOS, also":
            w.type(*(CUT * open(main_file).read().count(WORD) + SAVE))

def run(shell, name, how, block, before=(), same=False):
    home = os.path.realpath(tempfile.mkdtemp())
    open(os.path.join(home, ".%s_history" % shell), "w").write("echo old\n")
    old = Window(shell, home); old.type("echo hello", "echo " + WORD); old.leave("exit")
    a = Window(shell, home); a.type("echo hello", "echo " + WORD)
    b = a if same else Window(shell, home)
    if before:
        a.type(*before)
    steps(b, shell, home, block)
    if not same:
        b.leave("exit")
    mid = holds(home)
    a.leave(how)
    last = Window(shell, home); last.type("echo next"); last.leave("exit")
    print("%-5s %-58s closed with %-10s | after the steps: %s | at the end: %s" % (shell, name, how, mid, holds(home)))
    sys.stdout.flush(); shutil.rmtree(home)

block = open(sys.argv[1]).read()
subprocess.run("sw_vers", shell=True)
for shell in ["zsh", "bash"]:
    for how in ["exit", "the button"]:
        run(shell, "steps in a new window, the old one still open", how, block)
        run(shell, "the same, but `unset HISTFILE` typed in the old one first", how, block, before=["unset HISTFILE"])
        run(shell, "all steps typed in the window of the secret itself", how, block, same=True)
