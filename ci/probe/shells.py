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
        os.write(fd, l.encode() + b"\r")
        drain(1.0)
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

def main():
    subprocess.run("sw_vers; ls -l /usr/bin/nano /usr/bin/pico; /bin/zsh --version; /bin/bash --version | head -1; echo x | sed '/\\bx\\b/d'", shell=True)
    for f in ["/etc/zshrc", "/etc/zshrc_Apple_Terminal", "/etc/bashrc", "/etc/bashrc_Apple_Terminal"]:
        print("=====", f)
        sys.stdout.flush()
        subprocess.run(["cat", f])
    for shell in ["zsh", "bash"]:
        home = tempfile.mkdtemp()
        print("=====", shell, "first window")
        session(shell, home, str(uuid.uuid4()).upper(), ["echo hello", f"echo {WORD}", "exit"])
        show(home)
        print("=====", shell, "second window")
        print(session(shell, home, str(uuid.uuid4()).upper(),
              ['f=$HISTFILE; unset HISTFILE; echo "[$f]"; wc -c "$f"; grep -c blue""marker "$f"', "exit"]))
        show(home)
        shutil.rmtree(home)
main()
