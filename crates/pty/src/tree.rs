//! Ending what a terminal session leaves behind.
//!
//! Closing a pane hangs up its PTY, which only reaches the foreground job. Background jobs
//! (`server &`), programs that ignore `SIGHUP` (`nohup`) and anything a program started in
//! the meantime would keep running with nobody to see them. This ends them the way closing
//! a terminal window should: first a hang-up they may handle, then, after a short grace
//! period, `SIGKILL` for what is still there.
//!
//! What counts as belonging to a session: every process of the shell's session (job-control
//! shells put each job in a process group of its own, but in the same session) and every
//! descendant of the shell. A process that deliberately left both (a daemon that forked
//! away from its parent and started a session of its own) is not touched.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};

/// How long processes get to react to the hang-up before they are killed.
const GRACE: Duration = Duration::from_millis(600);
const POLL: Duration = Duration::from_millis(20);

/// A process, identified by its start time too so that a recycled id is never signalled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Member {
    pub(crate) pid: u32,
    started: u64,
}

fn snapshot() -> System {
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, ProcessRefreshKind::new());
    system
}

/// The live processes that belong to the session of the shell `root`, not counting it.
pub(crate) fn members(system: &System, root: u32) -> Vec<Member> {
    let root_pid = Pid::from_u32(root);
    let parents: HashMap<Pid, Option<Pid>> = system
        .processes()
        .iter()
        .map(|(pid, process)| (*pid, process.parent()))
        .collect();
    let own = std::process::id();
    let mut found = Vec::new();
    for (pid, process) in system.processes() {
        if *pid == root_pid
            || pid.as_u32() <= 1
            || pid.as_u32() == own
            || process.status() == ProcessStatus::Zombie
        {
            continue;
        }
        let in_session = process.session_id() == Some(root_pid);
        let mut descendant = false;
        let mut current = process.parent();
        // Bounded: a cycle in the table must not hang the cleanup.
        for _ in 0..256 {
            match current {
                Some(parent) if parent == root_pid => {
                    descendant = true;
                    break;
                }
                Some(parent) => current = parents.get(&parent).copied().flatten(),
                None => break,
            }
        }
        if in_session || descendant {
            found.push(Member {
                pid: pid.as_u32(),
                started: process.start_time(),
            });
        }
    }
    found
}

/// The members that are still running, judged by a fresh look at their ids.
fn alive(members: &[Member]) -> Vec<Member> {
    let pids: Vec<Pid> = members.iter().map(|m| Pid::from_u32(m.pid)).collect();
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), ProcessRefreshKind::new());
    members
        .iter()
        .copied()
        .filter(|member| {
            system
                .process(Pid::from_u32(member.pid))
                .is_some_and(|process| {
                    process.start_time() == member.started
                        && process.status() != ProcessStatus::Zombie
                })
        })
        .collect()
}

#[cfg(unix)]
fn signal(members: &[Member], signals: &[libc::c_int]) {
    for member in members {
        let Ok(pid) = libc::pid_t::try_from(member.pid) else {
            continue;
        };
        for signal in signals {
            // SAFETY: `kill` has no memory-safety preconditions; the id was checked
            // against the process table (and its start time) a moment ago.
            unsafe {
                libc::kill(pid, *signal);
            }
        }
    }
}

/// End every process of the session of the shell `root` (see the module docs). Blocks for
/// at most the grace period; call it off the UI thread.
#[cfg(unix)]
pub fn terminate_session(root: u32) {
    let found = members(&snapshot(), root);
    if found.is_empty() {
        return;
    }
    // SIGCONT too: a job stopped with Ctrl-Z would not act on the hang-up otherwise.
    signal(&found, &[libc::SIGHUP, libc::SIGCONT]);
    let deadline = Instant::now() + GRACE;
    let mut remaining = found;
    loop {
        std::thread::sleep(POLL);
        remaining = alive(&remaining);
        if remaining.is_empty() {
            return;
        }
        if Instant::now() >= deadline {
            break;
        }
    }
    signal(&remaining, &[libc::SIGKILL]);
}

#[cfg(not(unix))]
pub fn terminate_session(_root: u32) {}
