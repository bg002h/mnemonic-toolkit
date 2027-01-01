//! The text of `remedy::history_purge_block`: what a person is told about a secret that the shell
//! history may have kept. No step rewrites the main history: a person takes the command out. So the tests
//! hold the text word for word on every system, and run the lines that are printed in real shells,
//! with a stand-in named `nano` in place of the person. Each session has an empty HOME and history
//! file of its own. Published test words only.

use mnemonic_io_lib::remedy;

const SYSTEMS: [&str; 3] = ["linux", "macos", "windows"];

/// The block for `words` on `system`, as it is printed: the lines after the first carry six spaces.
fn printed(words: &str, system: &str) -> String {
    let mut lines = vec![
        "YOUR SHELL MAY HAVE KEPT THIS COMMAND, WITH THE SECRET, IN ITS HISTORY. If the secret guards real money, the safe way is a new one: copies can stay behind that nobody finds.".to_string(),
        "To take the command out, close every other terminal (tmux and screen sessions too), and in this one type:".to_string(),
        "  bash or zsh:  f=$HISTFILE; unset HISTFILE; nano \"$f\"".to_string(),
        "                then delete every line of the command, and save.".to_string(),
        "  fish:         history merge".to_string(),
        format!("                history delete --contains \"{words}\""),
        "                then answer with the number of every line that shows the command, each typed twice with two dots, as in 1..1 or 1..1 2..2".to_string(),
    ];
    if system == "macos" {
        lines.extend([
            "  macOS, also:  nano ~/.zsh_history".to_string(),
            "                then delete every line of the command there too, and save. Then type:".to_string(),
            "                (cd ~/.zsh_sessions && rm ./*.history*)".to_string(),
            "                This deletes the copies that Terminal keeps for each window (if you typed it exactly so, with the parentheses, an error means that there are none). For bash, type bash in the place of zsh in both lines. In Terminal the bash or zsh line above can open an empty file: these two are needed all the same. If you typed the command in fish, leave both lines out.".to_string(),
        ]);
    }
    lines.extend([
        "Look for the command, never for the secret: typing the secret would put it there again.".to_string(),
        "This does not prove that the secret is gone: your editor, your shell or a backup can hold a copy.".to_string(),
        "Then delete any file you pasted the secret from.".to_string(),
        "Last, close this terminal too: until then the up arrow can bring the command back.".to_string(),
    ]);
    lines.join("\n      ")
}

#[test]
fn the_block_is_the_printed_text_on_every_system() {
    for system in SYSTEMS {
        for words in ["me sysw pack", "me"] {
            assert_eq!(
                remedy::history_purge_block_on(words, system),
                printed(words, system),
                "{system}"
            );
        }
    }
    assert_eq!(
        remedy::history_purge_block("me"),
        printed("me", std::env::consts::OS)
    );
}

/// mnemonic-toolkit hands over a pattern for a tool and verb. The text names the words.
#[test]
fn a_caller_that_hands_over_a_pattern_is_named_by_its_words() {
    let pattern = "mnemonic[^[:alnum:]_./-][^[:alnum:]_./-]*inspect";
    for system in SYSTEMS {
        assert_eq!(
            remedy::history_purge_block_on(pattern, system),
            printed("mnemonic inspect", system)
        );
    }
}

#[cfg(unix)]
mod shells {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::time::Duration;

    use mnemonic_io_lib::remedy;

    const WORDS: &str = "me sysw pack";
    const SECRET: &str = "abandon abandon about";
    const OTHERS: [&str; 3] = ["echo keep-one", "make keep-two", "echo keep-three-é"];

    /// The editor in place of the person: it deletes the lines with the command and writes the
    /// file in place, as nano does. With no file name it has nothing to edit.
    const NANO: &str = "#!/bin/sh\n[ -f \"$1\" ] || exit 0\nsed '/me sysw pack/d' \"$1\" > \"$HOME/edit\" && cat \"$HOME/edit\" > \"$1\" && rm \"$HOME/edit\"\n";

    fn find(places: [&str; 2]) -> Option<String> {
        places
            .into_iter()
            .find(|p| Path::new(p).exists())
            .map(str::to_string)
    }

    fn shell(name: &str) -> Option<String> {
        let found = find([&format!("/bin/{name}"), &format!("/usr/bin/{name}")]);
        if found.is_none() {
            assert!(
                name == "zsh" && !cfg!(target_os = "macos"),
                "no {name} here"
            );
            eprintln!("NOT RUN: no zsh here");
        }
        found
    }

    struct Home {
        dir: tempfile::TempDir,
        history: PathBuf,
    }

    impl Home {
        fn new(linked: bool) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let history = dir.path().join("history");
            if linked {
                std::fs::write(dir.path().join("real"), "").unwrap();
                std::os::unix::fs::symlink("real", &history).unwrap();
            }
            let bin = dir.path().join("bin");
            std::fs::create_dir(&bin).unwrap();
            std::fs::write(bin.join("nano"), NANO).unwrap();
            std::fs::set_permissions(bin.join("nano"), std::fs::Permissions::from_mode(0o700))
                .unwrap();
            Home { dir, history }
        }

        /// One terminal: type `lines` into an interactive shell and let it exit. Returns the
        /// history file.
        fn terminal(&self, name: &str, program: &str, opts: &str, lines: &[&str]) -> String {
            let home = self.dir.path();
            let mut command = Command::new(program);
            command
                .env_clear()
                .env("HOME", home)
                .env("ZDOTDIR", home)
                .env(
                    "PATH",
                    format!("{}:/usr/bin:/bin", home.join("bin").display()),
                )
                .env("TERM", "dumb")
                .env(
                    "LANG",
                    if cfg!(target_os = "macos") {
                        "en_US.UTF-8"
                    } else {
                        "C.UTF-8"
                    },
                )
                .current_dir(home)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            if name == "bash" {
                command
                    .args(["--norc", "--noprofile", "-i"])
                    .env("HISTFILE", &self.history);
            } else {
                // As a startup file does it: every new terminal has the settings.
                std::fs::write(
                    home.join(".zshrc"),
                    format!(
                        "HISTFILE='{}'\nHISTSIZE=1000\nSAVEHIST=1000\n{opts}\n",
                        self.history.display()
                    ),
                )
                .unwrap();
                command.args(["-d", "-i"]);
            }
            let mut input = String::new();
            if name == "bash" && !opts.is_empty() {
                input = format!("{opts}\n");
            }
            for line in lines {
                input.push_str(line);
                input.push('\n');
            }
            input.push_str("exit\n");
            let mut child = command.spawn().unwrap();
            let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
            child.wait_with_output().unwrap();
            String::from_utf8_lossy(&std::fs::read(&self.history).unwrap_or_default()).into_owned()
        }
    }

    /// The line for bash and zsh, taken from the printed text.
    fn printed_line() -> String {
        remedy::history_purge_block(WORDS)
            .lines()
            .find_map(|l| l.trim_start().strip_prefix("bash or zsh:  "))
            .expect("a line for bash and zsh")
            .to_string()
    }

    #[test]
    fn the_printed_bash_and_zsh_line_opens_the_history_for_the_editor() {
        let secret = format!("{WORDS} '{SECRET}'");
        let line = printed_line();
        for (name, opts) in [
            ("bash", ""),
            ("bash", "shopt -s histappend; PROMPT_COMMAND='history -a'"),
            ("bash", "HISTTIMEFORMAT='%F '"),
            ("zsh", ""),
            ("zsh", "setopt share_history"),
            ("zsh", "setopt ksh_arrays"),
        ] {
            let Some(program) = shell(name) else { continue };
            // zsh puts a plain file in the place of a link, so it is not run on one.
            for linked in [false, true] {
                if linked && name == "zsh" {
                    continue;
                }
                let at = format!("{name} {opts} linked={linked}");
                let home = Home::new(linked);
                let mut first: Vec<&str> = OTHERS.to_vec();
                first.push(&secret);
                let control = home.terminal(name, &program, opts, &first);
                assert!(control.contains(SECRET), "{at}: CONTROL\n{control}");
                home.terminal(name, &program, opts, &[&line]);
                let after = home.terminal(name, &program, opts, &["true"]);
                assert!(!after.contains("abandon"), "{at}\n{after}");
                for other in ["keep-one", "keep-two", "keep-three"] {
                    assert!(after.contains(other), "{at}\n{after}");
                }
                assert_eq!(
                    std::fs::symlink_metadata(&home.history)
                        .unwrap()
                        .is_symlink(),
                    linked,
                    "{at}"
                );
            }
        }
    }

    /// The steps as a person follows them: the command and the printed line in one and the same
    /// terminal, which is closed at the end.
    #[test]
    fn the_printed_line_typed_in_the_terminal_of_the_command_leaves_no_copy() {
        let secret = format!("{WORDS} '{SECRET}'");
        let line = printed_line();
        for (name, opts) in [
            ("bash", ""),
            ("bash", "shopt -s histappend"),
            ("zsh", ""),
            ("zsh", "setopt share_history"),
        ] {
            let Some(program) = shell(name) else { continue };
            let home = Home::new(false);
            home.terminal(name, &program, opts, &OTHERS);
            home.terminal(name, &program, opts, &[&secret, &line]);
            let after = home.terminal(name, &program, opts, &["true"]);
            assert!(!after.contains("abandon"), "{name} {opts}\n{after}");
            assert!(after.contains("keep-one"), "{name} {opts}\n{after}");
        }
    }

    /// The two commands for macOS, taken from the printed text and run in zsh and bash: the main
    /// file is opened by its name and keeps the other commands, the copies of each window go, and
    /// the .session file beside them stays. The window does not move: a file that was pasted from
    /// can be deleted by its name afterwards. The line that deletes is typed once more with a blank
    /// too many before its last star: a file in the folder where the window opens stays.
    #[test]
    fn the_printed_macos_lines_reach_the_main_file_and_the_copies_of_each_window() {
        let block = remedy::history_purge_block_on(WORDS, "macos");
        let nano = block
            .lines()
            .find_map(|l| l.trim_start().strip_prefix("macOS, also:  "))
            .expect("a line for macOS");
        let delete = block
            .lines()
            .map(str::trim_start)
            .find(|l| l.starts_with("(cd "))
            .expect("a line for the copies");
        // The text says: for bash, type bash in the place of zsh in both lines.
        for name in ["zsh", "bash"] {
            let Some(program) = shell(name) else { continue };
            let delete = delete.replace("zsh", name);
            let home = Home::new(false);
            let main = home.dir.path().join(format!(".{name}_history"));
            let sessions = home.dir.path().join(format!(".{name}_sessions"));
            let secret = format!("echo keep-one\n{WORDS} '{SECRET}'\necho keep-two\n");
            std::fs::write(&main, &secret).unwrap();
            std::fs::create_dir(&sessions).unwrap();
            for copy in ["A1.history", "A1.historynew", "B2.history"] {
                std::fs::write(sessions.join(copy), &secret).unwrap();
            }
            std::fs::write(sessions.join("A1.session"), "").unwrap();
            let pasted = home.dir.path().join("pasted.txt");
            std::fs::write(&pasted, SECRET).unwrap();
            home.terminal(
                name,
                &program,
                "",
                &[&nano.replace("zsh", name), &delete, "rm pasted.txt"],
            );
            assert!(!pasted.exists(), "{name}: the window moved");
            assert_eq!(
                std::fs::read_to_string(&main).unwrap(),
                "echo keep-one\necho keep-two\n",
                "{name}"
            );
            let left: Vec<_> = std::fs::read_dir(&sessions)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            assert_eq!(left, ["A1.session"], "{name}");

            let slip = delete.replace(".history*", ".history *");
            assert_ne!(slip, delete);
            let own = home.dir.path().join("own.txt");
            std::fs::write(&own, "").unwrap();
            // zsh asks before `rm *`, and stops where a name with a star finds nothing.
            std::fs::write(sessions.join("A1.history"), "").unwrap();
            let opts = if name == "zsh" {
                "setopt rm_star_silent"
            } else {
                ""
            };
            home.terminal(name, &program, opts, &[&slip]);
            assert!(own.exists(), "{name}: {slip}");
        }
    }

    /// The fish on PATH. Without one the test says `NOT RUN` and passes, except on Linux, where CI
    /// installs fish and its absence is a failure.
    fn fish() -> Option<String> {
        let found = std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|dir| dir.join("fish"))
                .find(|p| p.is_file())
        });
        if found.is_none() {
            assert!(!cfg!(target_os = "linux"), "fish is required on PATH");
            eprintln!("NOT RUN: no fish here");
        }
        found.map(|p| p.display().to_string())
    }

    /// What a fish terminal has shown in `screen`, without the terminal's escape sequences.
    fn screen_text(screen: &Path) -> String {
        let raw = String::from_utf8_lossy(&std::fs::read(screen).unwrap_or_default()).into_owned();
        let mut text = String::new();
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            match c {
                '\x1b' => match chars.next() {
                    // CSI: up to its final byte. OSC and DCS: up to BEL or ESC \.
                    Some('[') => while chars.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
                    Some(']' | 'P') => {
                        while let Some(c) = chars.next() {
                            if c == '\x07' || (c == '\x1b' && chars.next().is_some()) {
                                break;
                            }
                        }
                    }
                    Some('(') => drop(chars.next()),
                    _ => {}
                },
                '\r' => {}
                c => text.push(c),
            }
        }
        text
    }

    fn wait_for(screen: &Path, what: &str) {
        for _ in 0..600 {
            if screen_text(screen).contains(what) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("fish did not print {what:?}:\n{}", screen_text(screen));
    }

    /// A fish terminal on a pty (`script`) that stays open. What it shows goes to `screen`.
    fn fish_open(fish: &str, home: &Path, screen: &Path) -> Child {
        Command::new("/usr/bin/timeout")
            .args(["90", "/usr/bin/script", "-qfc"])
            .arg(format!("{fish} -i"))
            .arg(screen)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_CONFIG_HOME", home.join("config"))
            // fish asks for answers that a `dumb` terminal is not asked for.
            .env("TERM", "xterm")
            .current_dir(home)
            .spawn()
            .expect("`script` and `timeout` give fish a pty")
    }

    /// Types `exit` into the terminal and waits for its end.
    fn fish_exit(mut child: Child, mut stdin: ChildStdin, screen: &Path) {
        // What is typed while fish still deletes can be lost, so `exit` is typed again when fish is
        // still there much later. Not often: fish 4 does not start while input keeps coming.
        let mut ticks = 0_u32;
        while child.try_wait().unwrap().is_none() {
            if ticks % 200 == 0 {
                let _ = writeln!(stdin, "exit");
            }
            ticks += 1;
            std::thread::sleep(Duration::from_millis(100));
        }
        let status = child.wait().unwrap();
        assert_ne!(
            status.code(),
            Some(124),
            "fish did not end:\n{}",
            screen_text(screen)
        );
    }

    /// One fish terminal: the lines, then `exit`. With `pick`, it does what the printed text tells
    /// a person to do: it waits for fish's list and question, types the number that stands before
    /// the line holding `pick` twice with two dots (fish 3.7.0 refuses a single number that is the
    /// last of the list), and waits for fish to say that it deletes.
    /// Returns `fish_history` and the screen.
    // Every path that returns calls `wait`; after a panic, `timeout` ends the process.
    #[allow(clippy::zombie_processes)]
    fn fish_terminal(
        fish: &str,
        home: &Path,
        lines: &[&str],
        pick: Option<&str>,
    ) -> (String, String) {
        let screen = home.join("screen");
        // fish does not show a new terminal what was saved in the second in which it started.
        if pick.is_some() {
            std::thread::sleep(Duration::from_secs(2));
        }
        let mut child = fish_open(fish, home, &screen);
        let mut stdin = child.stdin.take().unwrap();
        for line in lines {
            writeln!(stdin, "{line}").unwrap();
        }
        if let Some(pick) = pick {
            // The question comes after the list, so the list is whole once it shows.
            wait_for(&screen, "Delete which entries?");
            let list = screen_text(&screen);
            let number = list
                .lines()
                .filter_map(|l| l.trim().strip_prefix('[')?.split_once("] "))
                .find(|(_, command)| command.contains(pick))
                .map(|(number, _)| number.to_string())
                .unwrap_or_else(|| panic!("no numbered line holds {pick:?}:\n{list}"));
            writeln!(stdin, "{number}..{number}").unwrap();
            wait_for(&screen, "Deleting history entry");
        }
        fish_exit(child, stdin, &screen);
        let history =
            std::fs::read_to_string(home.join("data/fish/fish_history")).unwrap_or_default();
        (history, screen_text(&screen))
    }

    /// The files under `dir` that hold the secret's words.
    fn files_with_the_secret(dir: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                found.extend(files_with_the_secret(&entry.path()));
            } else if kind.is_file()
                && String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap())
                    .contains("abandon")
            {
                found.push(entry.path());
            }
        }
        found
    }

    /// Two terminals open at once. The command is typed in the other one, which is closed; the
    /// printed lines for fish are typed one after the other in the first, which is closed last.
    /// Linux only: the pty harness is util-linux's.
    #[test]
    #[cfg(target_os = "linux")]
    #[allow(clippy::zombie_processes)]
    fn the_printed_fish_lines_reach_a_command_typed_in_another_terminal() {
        let Some(fish) = fish() else { return };
        let block = remedy::history_purge_block(WORDS);
        let printed: Vec<&str> = block
            .lines()
            .map(str::trim_start)
            .map(|l| l.strip_prefix("fish:         ").unwrap_or(l))
            .filter(|l| l.starts_with("history "))
            .collect();
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        // The screens are outside HOME: they show what was typed and are not the shell's.
        let screens = tempfile::tempdir().unwrap();
        let first = screens.path().join("first");
        let other = screens.path().join("other");
        fish_terminal(&fish, home, &["echo keep-one"], None);

        let mut hand = fish_open(&fish, home, &first);
        let mut hand_in = hand.stdin.take().unwrap();
        writeln!(hand_in, "echo first-is-(echo open)").unwrap();
        wait_for(&first, "first-is-open");

        let secret = format!("{WORDS} '{SECRET}'");
        let mut second = fish_open(&fish, home, &other);
        let mut second_in = second.stdin.take().unwrap();
        writeln!(second_in, "{secret}").unwrap();
        fish_exit(second, second_in, &other);
        assert!(!files_with_the_secret(home).is_empty(), "CONTROL");

        // `history merge` can miss what was saved in the second in which it runs.
        std::thread::sleep(Duration::from_secs(2));
        for line in printed {
            writeln!(hand_in, "{line}").unwrap();
        }
        wait_for(&first, "Delete which entries?");
        // As the text says: the number of every line that shows the command, each typed twice.
        let answer: Vec<String> = screen_text(&first)
            .lines()
            .filter_map(|l| l.trim().strip_prefix('[')?.split_once("] "))
            .filter(|(_, command)| command.contains(WORDS))
            .map(|(number, _)| format!("{number}..{number}"))
            .collect();
        writeln!(hand_in, "{}", answer.join(" ")).unwrap();
        wait_for(&first, "Deleting history entry");
        fish_exit(hand, hand_in, &first);

        let (after, screen) = fish_terminal(&fish, home, &["true"], None);
        let left = files_with_the_secret(home);
        assert!(left.is_empty(), "{left:?}\n{after}\n{screen}");
        assert!(after.contains("keep-one"), "{after}\n{screen}");
    }

    /// Linux only: the pty harness is util-linux's.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_printed_fish_line_deletes_the_command_whose_number_is_typed() {
        let Some(fish) = fish() else { return };
        let line = remedy::history_purge_block(WORDS)
            .lines()
            .find_map(|l| {
                l.trim_start()
                    .strip_prefix("history delete ")
                    .map(|_| l.trim_start())
            })
            .expect("a line for fish")
            .to_string();
        let dir = tempfile::tempdir().unwrap();
        let secret = format!("{WORDS} '{SECRET}'");
        let (control, screen) = fish_terminal(&fish, dir.path(), &["echo keep-one", &secret], None);
        assert!(control.contains(SECRET), "CONTROL\n{control}\n{screen}");
        let (after, screen) = fish_terminal(&fish, dir.path(), &[&line], Some(SECRET));
        assert!(!after.contains("abandon"), "{after}\n{screen}");
        assert!(after.contains("keep-one"), "{after}\n{screen}");
    }
}
