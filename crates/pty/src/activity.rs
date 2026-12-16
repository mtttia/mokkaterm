//! Best-effort process inspection for tab-close confirmation.
//! Run this off the UI thread; process information is an instantaneous snapshot.
use std::collections::{HashMap, HashSet};
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    Busy,
    Unknown,
}

/// Check all sessions in a tab. Unknown is conservative: the caller should ask.
pub fn tab_activity(shells: &[Option<u32>]) -> Activity {
    tabs_activity(&[shells.to_vec()])[0]
}

/// Check several tabs against a single process snapshot, one result per tab.
pub fn tabs_activity(tabs: &[Vec<Option<u32>>]) -> Vec<Activity> {
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());
    let parents: HashMap<Pid, Option<Pid>> = system
        .processes()
        .iter()
        .map(|(pid, p)| (*pid, p.parent()))
        .collect();
    tabs.iter()
        .map(|shells| snapshot_activity(&system, &parents, shells))
        .collect()
}

fn snapshot_activity(
    system: &System,
    parents: &HashMap<Pid, Option<Pid>>,
    shells: &[Option<u32>],
) -> Activity {
    if shells.is_empty() || shells.iter().any(Option::is_none) {
        return Activity::Unknown;
    }
    let roots: HashSet<Pid> = shells
        .iter()
        .flatten()
        .map(|id| Pid::from_u32(*id))
        .collect();
    let mut sessions = HashSet::new();
    for pid in &roots {
        let Some(process) = system.process(*pid) else {
            return Activity::Unknown;
        };
        let Some(session) = process.session_id() else {
            return Activity::Unknown;
        };
        // portable-pty uses setsid() for a spawned shell. A different session
        // cannot be attributed confidently to this tab.
        if session != *pid {
            return Activity::Unknown;
        }
        sessions.insert(session);
        let name = process.name().to_string_lossy().to_ascii_lowercase();
        if !matches!(
            name.as_str(),
            "sh" | "dash"
                | "bash"
                | "zsh"
                | "fish"
                | "nu"
                | "nushell"
                | "pwsh"
                | "ksh"
                | "csh"
                | "tcsh"
                | "elvish"
                | "xonsh"
        ) {
            return Activity::Busy;
        }
    }
    for (pid, process) in system.processes() {
        // `Dead` can denote uninterruptible I/O on some platforms; keep it
        // conservative. A zombie has already exited.
        if roots.contains(pid) || process.status() == ProcessStatus::Zombie {
            continue;
        }
        if process
            .session_id()
            .is_some_and(|id| sessions.contains(&id))
        {
            return Activity::Busy;
        }
        // Include descendants that started their own session.
        let mut current = process.parent();
        let mut visited = HashSet::new();
        while let Some(parent) = current {
            if roots.contains(&parent) {
                return Activity::Busy;
            }
            if !visited.insert(parent) {
                break;
            }
            current = parents.get(&parent).copied().flatten();
        }
    }
    Activity::Idle
}

/// A coding agent that runs in a terminal and that the window pays attention to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Agent {
    Claude,
    Codex,
}

impl Agent {
    /// The agent a program is, from its name and its first arguments: the native
    /// binaries are called `claude` and `codex`, and the npm packages run as a script
    /// of an interpreter (`node …/claude`, `node …/@openai/codex/bin/codex.js`).
    pub fn from_command(name: &str, args: &[String]) -> Option<Self> {
        let base = |text: &str| {
            let file = text.rsplit('/').next().unwrap_or(text);
            file.strip_suffix(".js")
                .or_else(|| file.strip_suffix(".mjs"))
                .unwrap_or(file)
                .to_ascii_lowercase()
        };
        let from_word = |word: &str| match word {
            "claude" | "claude-code" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            _ => None,
        };
        if let Some(agent) = from_word(&base(name)) {
            return Some(agent);
        }
        if !matches!(
            base(name).as_str(),
            "node" | "nodejs" | "bun" | "deno" | "tsx"
        ) {
            return None;
        }
        // The script is the first argument that is not an option of the interpreter.
        let script = args.iter().skip(1).find(|arg| !arg.starts_with('-'))?;
        if script.contains("/@anthropic-ai/claude-code") {
            return Some(Self::Claude);
        }
        if script.contains("/@openai/codex") {
            return Some(Self::Codex);
        }
        from_word(&base(script))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        }
    }
}

/// The directory the process `pid` is in, when the system tells. Unlike OSC 7 it needs
/// nothing from the shell. Reads one process, so it is quick enough for the UI thread.
pub fn process_directory(pid: u32) -> Option<std::path::PathBuf> {
    use sysinfo::UpdateKind;
    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        ProcessRefreshKind::new().with_cwd(UpdateKind::Always),
    );
    let directory = system.process(pid)?.cwd()?.to_path_buf();
    directory.is_dir().then_some(directory)
}

/// Which agent, if any, runs in the session of each shell. One entry per shell; `None`
/// when none does or the shell is unknown. Run this off the UI thread.
pub fn shells_agents(shells: &[Option<u32>]) -> Vec<Option<Agent>> {
    use sysinfo::UpdateKind;
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());
    let sessions: Vec<Vec<crate::tree::Member>> = shells
        .iter()
        .map(|shell| {
            shell
                .map(|pid| crate::tree::members(&system, pid))
                .unwrap_or_default()
        })
        .collect();
    // Command lines are only read for the processes of the sessions: it is the costly part.
    let pids: Vec<Pid> = sessions
        .iter()
        .flatten()
        .map(|member| Pid::from_u32(member.pid))
        .collect();
    if pids.is_empty() {
        return vec![None; shells.len()];
    }
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        ProcessRefreshKind::new().with_cmd(UpdateKind::OnlyIfNotSet),
    );
    sessions
        .iter()
        .map(|members| {
            members.iter().find_map(|member| {
                let process = system.process(Pid::from_u32(member.pid))?;
                let name = process.name().to_string_lossy();
                let args: Vec<String> = process
                    .cmd()
                    .iter()
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect();
                Agent::from_command(&name, &args)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::Agent;

    #[test]
    fn the_directory_of_a_process_is_read_from_the_system() {
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        let found = super::process_directory(std::process::id()).unwrap();
        assert_eq!(found.canonicalize().unwrap(), here);
        assert_eq!(super::process_directory(u32::MAX - 1), None);
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| (*a).to_owned()).collect()
    }

    #[test]
    fn agents_are_recognised_by_name_and_script() {
        assert_eq!(Agent::from_command("claude", &[]), Some(Agent::Claude));
        assert_eq!(Agent::from_command("codex", &[]), Some(Agent::Codex));
        assert_eq!(
            Agent::from_command(
                "node",
                &args(&[
                    "node",
                    "/usr/lib/node_modules/@anthropic-ai/claude-code/cli.js"
                ])
            ),
            Some(Agent::Claude)
        );
        assert_eq!(
            Agent::from_command("node", &args(&["node", "--no-warnings", "/opt/bin/codex"])),
            Some(Agent::Codex)
        );
        assert_eq!(
            Agent::from_command("node", &args(&["node", "/x/@openai/codex/bin/codex.js"])),
            Some(Agent::Codex)
        );
    }

    #[test]
    fn other_programs_are_not_agents() {
        for (name, list) in [
            ("vim", args(&["vim", "claude"])),
            ("node", args(&["node", "server.js"])),
            ("node", args(&["node", "claude.md"])),
            ("zsh", args(&["zsh"])),
            ("less", args(&["less", "codex"])),
        ] {
            assert_eq!(Agent::from_command(name, &list), None, "{name} {list:?}");
        }
    }
}
