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

KEEP = "echo hello"

def main():
    subprocess.run("sw_vers", shell=True)
    for shell in ["zsh", "bash"]:
        for steps in ["now", "new"]:
            home = tempfile.mkdtemp()
            for _ in range(2):
                session(shell, home, str(uuid.uuid4()).upper(), ["echo hello", f"echo {WORD}", "echo later", "exit"])
            print("=====", shell, steps, "before"); show(home)
            # In the editor: find the word, cut the line, until it is not found; save.
            find = "\x17" + WORD + "\r"
            def edit(name, n):
                return [f"nano {name}"] + [find, "\x0b"] * n + ["\x0f", "", "\x18"]
            files = []
            if steps == "new":
                files = ["~/.%s_history" % shell]
            d = os.path.join(home, ".%s_sessions" % shell)
            files += ["~/.%s_sessions/%s" % (shell, f) for f in sorted(os.listdir(d)) if WORD.encode() in open(os.path.join(d, f), "rb").read()]
            lines = ["f=$HISTFILE; unset HISTFILE; nano \"$f\"", "\x18"]
            for f in files:
                n = open(f.replace("~", home), "rb").read().count(WORD.encode())
                lines += edit(f, n)
            out = session(shell, home, str(uuid.uuid4()).upper(), lines + ["exit"])
            session(shell, home, str(uuid.uuid4()).upper(), ["exit"])
            print("=====", shell, steps, "after"); show(home)
            h = os.path.join(home, ".%s_history" % shell)
            print("other commands kept:", open(h, "rb").read().count(b"echo hello") if os.path.exists(h) else None)
            shutil.rmtree(home)
main()
