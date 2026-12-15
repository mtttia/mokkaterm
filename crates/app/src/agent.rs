//! Noticing that a coding agent (Claude Code, Codex) finished a task.
//!
//! Neither agent tells the terminal when it is done, so this reads what is visible from
//! outside: which agent runs in the pane (a process poll, see
//! `mokkaterm_pty::activity::shells_agents`) and when it draws. While an agent works its
//! screen keeps changing (a spinner, a timer, streamed text); when it waits for the user
//! the screen goes still. A task is working time of at least [`MIN_WORK`] followed by
//! [`QUIET`] without output. What the user types is not the agent's: echoes of key
//! presses are left out. An agent that exits right after working counts as finished too
//! (`codex exec …`).

use mokkaterm_pty::activity::Agent;
use std::time::{Duration, Instant};

/// How long the screen must stay still for the agent to count as waiting.
pub(crate) const QUIET: Duration = Duration::from_secs(3);
/// How long the agent must have been drawing for it to have been working on something:
/// a redraw after a resize or a short answer is not a task.
pub(crate) const MIN_WORK: Duration = Duration::from_secs(5);
/// Output this soon after a key press is the echo of the key.
const ECHO: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(crate) struct AgentTracker {
    agent: Option<Agent>,
    /// When the current stretch of output began.
    working_since: Option<Instant>,
    last_output: Option<Instant>,
    last_input: Option<Instant>,
}

impl AgentTracker {
    #[cfg(test)]
    pub(crate) fn agent(&self) -> Option<Agent> {
        self.agent
    }

    /// The user typed or pasted something.
    pub(crate) fn input(&mut self, now: Instant) {
        self.last_input = Some(now);
    }

    /// The pane drew something. Returns the agent when this ends a task that had gone
    /// quiet without a poll noticing yet.
    pub(crate) fn output(&mut self, now: Instant) -> Option<Agent> {
        let agent = self.agent?;
        if self
            .last_input
            .is_some_and(|input| now.duration_since(input) < ECHO)
        {
            return None;
        }
        let finished = self.finish_if_quiet(now);
        self.working_since.get_or_insert(now);
        self.last_output = Some(now);
        finished.then_some(agent)
    }

    /// Look again, with the agent now running in the pane (`None` when none is). Returns
    /// the agent when a task just finished.
    pub(crate) fn poll(&mut self, now: Instant, agent: Option<Agent>) -> Option<Agent> {
        let before = self.agent;
        if before != agent {
            self.agent = agent;
            // The agent left (or was replaced): what it was doing is over.
            let done = before.filter(|_| self.worked());
            self.working_since = None;
            self.last_output = None;
            return done;
        }
        let agent = agent?;
        self.finish_if_quiet(now).then_some(agent)
    }

    /// Whether the stretch of output so far was long enough to be a task.
    fn worked(&self) -> bool {
        matches!((self.working_since, self.last_output), (Some(since), Some(last))
            if last.duration_since(since) >= MIN_WORK)
    }

    /// End the stretch of output if the screen has been still for [`QUIET`]. Returns
    /// whether it was a task.
    fn finish_if_quiet(&mut self, now: Instant) -> bool {
        let Some(last) = self.last_output else {
            return false;
        };
        if now.duration_since(last) < QUIET {
            return false;
        }
        let task = self.worked();
        self.working_since = None;
        self.last_output = None;
        task
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(origin: Instant, s: f32) -> Instant {
        origin + Duration::from_secs_f32(s)
    }

    /// The agent draws every half second from `from` to `to`.
    fn draw(t: &mut AgentTracker, origin: Instant, from: f32, to: f32) {
        let mut at = from;
        while at <= to {
            t.output(secs(origin, at));
            at += 0.5;
        }
    }

    #[test]
    fn a_task_ends_when_the_screen_goes_still() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        assert_eq!(t.poll(now, Some(Agent::Claude)), None);
        draw(&mut t, now, 1., 12.);
        // Still drawing a moment ago: not done yet.
        assert_eq!(t.poll(secs(now, 13.5), Some(Agent::Claude)), None);
        assert_eq!(
            t.poll(secs(now, 15.5), Some(Agent::Claude)),
            Some(Agent::Claude)
        );
        // It is told once.
        assert_eq!(t.poll(secs(now, 17.), Some(Agent::Claude)), None);
    }

    #[test]
    fn short_activity_is_not_a_task() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        t.poll(now, Some(Agent::Codex));
        draw(&mut t, now, 1., 3.);
        assert_eq!(t.poll(secs(now, 10.), Some(Agent::Codex)), None);
    }

    #[test]
    fn typing_is_not_the_agent_working() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        t.poll(now, Some(Agent::Claude));
        // Ten seconds of typing: every key is echoed right after it is pressed.
        let mut at = 1.;
        while at < 11. {
            t.input(secs(now, at));
            t.output(secs(now, at + 0.05));
            at += 0.5;
        }
        assert_eq!(t.poll(secs(now, 20.), Some(Agent::Claude)), None);
    }

    #[test]
    fn the_agent_working_after_enter_counts() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        t.poll(now, Some(Agent::Claude));
        t.input(secs(now, 1.));
        t.output(secs(now, 1.05)); // the echo of Enter
        draw(&mut t, now, 1.6, 9.);
        assert_eq!(
            t.poll(secs(now, 13.), Some(Agent::Claude)),
            Some(Agent::Claude)
        );
    }

    #[test]
    fn a_pause_inside_a_task_does_not_split_it_into_two() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        t.poll(now, Some(Agent::Claude));
        draw(&mut t, now, 1., 4.);
        draw(&mut t, now, 5.5, 12.);
        assert_eq!(t.poll(secs(now, 13.), Some(Agent::Claude)), None);
        assert_eq!(
            t.poll(secs(now, 16.), Some(Agent::Claude)),
            Some(Agent::Claude)
        );
    }

    #[test]
    fn a_late_poll_does_not_lose_the_task_when_output_resumes() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        t.poll(now, Some(Agent::Claude));
        draw(&mut t, now, 1., 8.);
        // Nothing polled for a while; the next task starts drawing.
        assert_eq!(t.output(secs(now, 30.)), Some(Agent::Claude));
        assert_eq!(t.poll(secs(now, 31.), Some(Agent::Claude)), None);
    }

    #[test]
    fn an_agent_that_exits_after_working_has_finished() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        t.poll(now, Some(Agent::Codex));
        draw(&mut t, now, 1., 9.);
        assert_eq!(t.poll(secs(now, 10.), None), Some(Agent::Codex));
        assert_eq!(t.agent(), None);
        // Quitting an idle agent is not a task.
        t.poll(secs(now, 20.), Some(Agent::Codex));
        assert_eq!(t.poll(secs(now, 30.), None), None);
    }

    #[test]
    fn output_without_an_agent_is_ignored() {
        let now = Instant::now();
        let mut t = AgentTracker::default();
        draw(&mut t, now, 1., 20.);
        assert_eq!(t.poll(secs(now, 30.), None), None);
        t.poll(secs(now, 31.), Some(Agent::Claude));
        assert_eq!(t.poll(secs(now, 40.), Some(Agent::Claude)), None);
    }
}
