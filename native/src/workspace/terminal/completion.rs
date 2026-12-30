use super::{Kind, repository};
const COMMON: &str = "git ls cd dir pwd clear cls mkdir tree type cat echo where whoami ipconfig hostname ping curl ssh sftp code node npm pnpm yarn python pip cargo rustc docker powershell";
// Keep the priority of src/features/terminal/cmd-completion.ts.
const COMMANDS: &str = "status checkout commit switch add branch clone diff fetch init log merge pull push rebase reset restore revert show stash tag cherry-pick clean config remote rm mv blame bisect reflog worktree submodule apply archive describe grep help ls-files ls-remote merge-base range-diff rev-parse shortlog sparse-checkout";

#[derive(Default)]
pub(super) struct Cycle {
    expected: String,
    candidates: Vec<String>,
    next: usize,
    prefix: String,
    pub lookup: Option<Query>,
}

pub(super) struct Query {
    pub dir: String,
    line: String,
    cmd: String,
    remote: Option<String>,
    part: String,
}
fn safe(c: char) -> bool {
    c.is_alphanumeric() || "_./+-".contains(c)
}
fn valid(s: &str) -> bool {
    s.starts_with(|c: char| c.is_alphanumeric() || c == '_') && s.chars().all(safe)
}
impl Query {
    pub fn resolve(&self, rows: &[assistant_core::branch::Choice]) -> Vec<String> {
        let mut names = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut add = |s: &str| {
            if valid(s) && s.starts_with(&self.part) && seen.insert(s.to_owned()) {
                names.push(s.to_owned())
            }
        };
        for b in rows {
            let short = b.name.split_once('/');
            match self.cmd.as_str() {
                "push" | "branch" => {
                    if !b.remote {
                        add(&b.name)
                    }
                }
                "pull" => {
                    if b.remote
                        && let Some((r, n)) = short
                        && Some(r) == self.remote.as_deref()
                    {
                        add(n)
                    }
                }
                "switch" | "checkout" if b.remote => {
                    if let Some((_, n)) = short {
                        add(n)
                    }
                    if self.cmd == "checkout" {
                        add(&b.name)
                    }
                }
                _ => add(&b.name),
            }
        }
        names
    }
}
pub(super) fn prompt(screen: &vt100::Screen) -> Option<String> {
    if screen.alternate_screen() || screen.scrollback() != 0 || screen.hide_cursor() {
        return None;
    }
    let (row, col) = screen.cursor_position();
    if !screen
        .contents_between(row, col, row, screen.size().1)
        .trim()
        .is_empty()
    {
        return None;
    }
    let mut first = row;
    while first > 0 && screen.row_wrapped(first - 1) {
        first -= 1;
    }
    let line = screen.contents_between(first, 0, row, col);
    Some(line)
}
// Read a single local command line only at the end of a standard prompt.
pub(super) fn split_prompt(kind: Kind, line: &str) -> Option<(&str, &str)> {
    let end = line.find('>')? + 1;
    repository::directory(kind, &line[..end])?;
    let input = &line[end..];
    let input = if kind == Kind::PowerShell {
        input.strip_prefix(' ').unwrap_or(input)
    } else {
        input
    };
    let dir = line[..end - 1]
        .strip_prefix("PS ")
        .or_else(|| line[..end - 1].strip_prefix("CMD "))
        .unwrap_or(&line[..end - 1]);
    Some((dir, input))
}

// Keep pending printable keystrokes until ConPTY catches up. Never reconstruct
// edits across a different prompt, alternate screen, or cursor movement.
#[derive(Default)]
pub(super) struct Draft(Option<String>);
impl Draft {
    pub fn line(&self, kind: Kind, screen: &vt100::Screen) -> Option<String> {
        let echoed = prompt(screen)?;
        split_prompt(kind, &echoed)?;
        if let Some(expected) = &self.0
            && expected.starts_with(&echoed)
        {
            return Some(expected.clone());
        }
        Some(echoed)
    }
    pub fn sent(&mut self, kind: Kind, screen: &vt100::Screen, bytes: &[u8]) -> Option<String> {
        let line = self.line(kind, screen);
        self.0 = None;
        let mut line = line?;
        let (_, input) = split_prompt(kind, &line)?;
        let base = line.len() - input.len();
        let submit = bytes.ends_with(b"\r");
        let text = std::str::from_utf8(bytes.strip_suffix(b"\r").unwrap_or(bytes)).ok()?;
        for c in text.chars() {
            if c == '\x7f' && line.len() > base {
                line.pop();
            } else if c.is_control() {
                return None;
            } else {
                line.push(c)
            }
        }
        if submit {
            return Some(line[base..].to_string());
        }
        if line.len() <= 1024 {
            self.0 = Some(line)
        }
        None
    }
}

pub(super) fn history_matches<'a>(
    input: &'a str,
    rows: &'a [String],
) -> impl Iterator<Item = &'a String> {
    rows.iter().filter(move |s| {
        input.len() >= 2
            && s.len() > input.len()
            && s.get(..input.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(input))
    })
}

// The line editor has its own cycle and never sends Tab to the PTY.
#[derive(Default)]
pub(super) struct LineCycle {
    expected: String,
    matches: Vec<String>,
    next: usize,
}
impl LineCycle {
    pub fn complete_field(&mut self, input: &str, rows: &[String]) -> Option<String> {
        if input.is_empty() {
            return None;
        }
        if self.expected != input {
            self.matches = history_matches(input, rows).cloned().collect();
            let lower = input.to_ascii_lowercase();
            let (prefix, words) = if lower.starts_with("git ") {
                ("git ", COMMANDS)
            } else {
                ("", COMMON)
            };
            for word in words.split_whitespace() {
                let option = format!("{prefix}{word}");
                if option.starts_with(&lower) && option != lower && !self.matches.contains(&option)
                {
                    self.matches.push(option)
                }
            }
            self.next = 0;
        }
        self.expected = self.matches.get(self.next)?.clone();
        self.next = (self.next + 1) % self.matches.len();
        Some(self.expected.clone())
    }
}

impl Cycle {
    pub fn finish(
        &mut self,
        screen: &vt100::Screen,
        q: Query,
        names: Vec<String>,
    ) -> Option<Vec<u8>> {
        if prompt(screen)? != q.line {
            return None;
        }
        Some(
            self.insert(&q.line, &q.part, names, 0)
                .unwrap_or_else(|| vec![9]),
        )
    }
    pub fn tab(&mut self, kind: Kind, line: String, rows: &[String]) -> Option<Vec<u8>> {
        let previous = std::mem::take(self);
        let (dir, input) = split_prompt(kind, &line)?;
        if previous.expected == line {
            return self.insert(
                &line,
                &line[previous.prefix.len()..],
                previous.candidates,
                previous.next,
            );
        }
        if input.is_empty() || input.starts_with(' ') {
            return None;
        }
        let mut names = history_matches(input, rows).cloned().collect::<Vec<_>>();
        if !input.contains(' ') {
            let q = input.to_ascii_lowercase();
            for name in COMMON.split_whitespace().filter(|s| s.starts_with(&q)) {
                if !names.iter().any(|s| s == name) {
                    names.push(name.to_owned())
                }
            }
            return self.insert(&line, input, names, 0);
        }
        let (git, tail) = input.split_once(' ')?;
        if !git.eq_ignore_ascii_case("git") && !git.eq_ignore_ascii_case("git.exe") {
            return self.insert(&line, input, names, 0);
        }
        let part = tail.trim_start();
        if !names.is_empty() && part.contains(' ') {
            return self.insert(&line, input, names, 0);
        }
        if let Some((args, last)) = part.rsplit_once(' ') {
            if last.starts_with('-') || !last.chars().all(safe) {
                return None;
            }
            let args = args.split_ascii_whitespace().collect::<Vec<_>>();
            let cmd = args.first()?.to_ascii_lowercase();
            let remote = match (cmd.as_str(), &args[1..]) {
                (
                    "switch" | "checkout" | "merge" | "diff" | "rebase" | "log" | "show" | "branch",
                    [],
                )
                | ("branch", ["-d"]) => None,
                ("pull" | "push", [r]) if valid(r) => Some(r.to_string()),
                _ => return None,
            };
            self.lookup = Some(Query {
                dir: dir.trim_end().into(),
                cmd,
                remote,
                part: last.into(),
                line,
            });
            return None;
        }
        if !part.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-') {
            return None;
        }
        let q = part.to_ascii_lowercase();
        let prefix = &input[..input.len() - part.len()];
        for cmd in COMMANDS.split_whitespace().filter(|s| s.starts_with(&q)) {
            let name = format!("{prefix}{cmd}");
            if !names.contains(&name) {
                names.push(name)
            }
        }
        self.insert(&line, input, names, 0)
    }
    fn insert(
        &mut self,
        line: &str,
        part: &str,
        matches: Vec<String>,
        i: usize,
    ) -> Option<Vec<u8>> {
        let target = matches.get(i)?;
        let same = part
            .chars()
            .zip(target.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let mut edit = vec![127; part.chars().skip(same).map(char::len_utf16).sum()];
        edit.extend(target.chars().skip(same).collect::<String>().into_bytes());
        if matches.len() == 1 {
            edit.push(b' ');
        } else {
            self.prefix = line[..line.len() - part.len()].to_owned();
            self.expected = format!("{}{target}", &line[..line.len() - part.len()]);
            self.next = (i + 1) % matches.len();
            self.candidates = matches;
        }
        Some(edit)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_history_and_fast_typing() {
        let mut c = LineCycle::default();
        let rows = ["git status -sb".to_owned()];
        assert_eq!(
            c.complete_field("git st", &rows).as_deref(),
            Some("git status -sb")
        );
        assert_eq!(
            c.complete_field("git status -sb", &rows).as_deref(),
            Some("git status")
        );
        let mut parser = vt100::Parser::default();
        parser.process(br"C:\project>");
        let mut draft = Draft::default();
        for b in b"git status" {
            draft.sent(Kind::Cmd, parser.screen(), &[*b]);
        }
        assert_eq!(
            draft.sent(Kind::Cmd, parser.screen(), b"\r").as_deref(),
            Some("git status")
        );
        parser.process(b"\r\nPassword: ");
        assert!(draft.sent(Kind::Cmd, parser.screen(), b"ls\r").is_none());
    }
    #[test]
    fn powershell_history_cycles_and_native_fallback() {
        let rows = ["git status -sb".to_string(), "git stash list".to_string()];
        let mut cycle = Cycle::default();
        assert_eq!(
            cycle
                .tab(Kind::PowerShell, r"PS D:\src> git st".into(), &rows)
                .unwrap(),
            b"atus -sb"
        );
        let next = cycle
            .tab(Kind::PowerShell, r"PS D:\src> git status -sb".into(), &rows)
            .unwrap();
        assert!(next.ends_with(b"sh list"));
        assert!(
            cycle
                .tab(Kind::PowerShell, r"PS D:\src> cd proj".into(), &rows)
                .is_none()
        );
        assert!(
            cycle
                .tab(Kind::Ssh, r"PS D:\src> git st".into(), &rows)
                .is_none()
        );
        assert!(
            cycle
                .tab(Kind::Cmd, "Password: git st".into(), &rows)
                .is_none()
        );
    }
    #[test]
    fn branches_and_stale_prompts() {
        let rows = [
            "feature/a",
            "origin/feature/a",
            "origin/feature/中文",
            "origin/feature/a&bad",
            "other/feature/b",
        ]
        .map(|s| assistant_core::branch::Choice {
            name: s.into(),
            reference: String::new(),
            remote: !s.starts_with("feature"),
            blocked: None,
        });
        for (cmd, n) in [
            ("switch", 3),
            ("pull origin", 2),
            ("push origin", 1),
            ("branch -d", 1),
        ] {
            let mut p = vt100::Parser::default();
            p.process(format!(r"C:\work>git {cmd} feature/").as_bytes());
            let mut c = Cycle::default();
            c.tab(Kind::Cmd, prompt(p.screen()).unwrap(), &[]);
            let q = c.lookup.take().unwrap();
            let names = q.resolve(&rows);
            assert_eq!(names.len(), n);
            p.process(b"x");
            assert!(c.finish(p.screen(), q, names).is_none());
        }
    }
    #[test]
    fn cycle_and_fallback() {
        let mut cycle = Cycle::default();
        let mut p = vt100::Parser::default();
        p.process(br"C:\work>git st");
        assert_eq!(
            prompt(p.screen())
                .and_then(|line| cycle.tab(Kind::Cmd, line, &[]))
                .unwrap(),
            b"atus"
        );
        p.process(b"atus");
        assert_eq!(
            prompt(p.screen())
                .and_then(|line| cycle.tab(Kind::Cmd, line, &[]))
                .unwrap(),
            b"\x7f\x7f\x7fsh"
        );
        for line in [
            r"C:\work>git status -",
            r"C:\work>echo git st",
            r"password: git st",
            r"C:\work>git st & echo",
        ] {
            let mut p = vt100::Parser::default();
            p.process(line.as_bytes());
            assert!(
                prompt(p.screen())
                    .and_then(|line| cycle.tab(Kind::Cmd, line, &[]))
                    .is_none()
            );
        }
        let mut p = vt100::Parser::default();
        p.process(br"C:\work>git.exe chec");
        assert_eq!(
            prompt(p.screen())
                .and_then(|line| cycle.tab(Kind::Cmd, line, &[]))
                .unwrap(),
            b"kout "
        );
        p.process(b"\x1b[D");
        assert!(
            prompt(p.screen())
                .and_then(|line| cycle.tab(Kind::Cmd, line, &[]))
                .is_none()
        );
    }
}
