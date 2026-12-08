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
