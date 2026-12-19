//! Contract model for the simulation harness: seeded replay determinism,
//! invariant checking during a run, and failure minimization that keeps the
//! shortest failing prefix.
//!
//! Models the normative rules in README.md: deterministic seeded scenarios,
//! invariant checks, failure minimization; results replay exactly.

/// Deterministic LCG shared by the harness and every scenario.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn pick(&mut self, n: u64) -> u64 { self.next() % n.max(1) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event { Inject(usize), Crash(usize), Heal(usize) }

/// One simulated step of a small cluster: n nodes holding tokens.
/// Invariant: total tokens are conserved — crashes park a node's tokens
/// (still held), heals resume it, and only Inject changes the total.
struct Sim {
    nodes: Vec<usize>,
    crashed: Vec<bool>,
    events: Vec<Event>,
    initial: usize,  // tokens present at construction
    injected: usize, // tokens added by Inject events so far
}

impl Sim {
    fn new(n: usize, tokens: usize) -> Self {
        let mut nodes = vec![0usize; n];
        for t in 0..tokens {
            nodes[t % n] += 1;
        }
        Self {
            nodes,
            crashed: vec![false; n],
            events: Vec::new(),
            initial: tokens,
            injected: 0,
        }
    }
    fn total(&self) -> usize { self.nodes.iter().sum::<usize>() }
    fn run_event(&mut self, e: Event) {
        self.events.push(e.clone());
        match e {
            Event::Inject(amount) => {
                self.nodes[0] += amount;
                self.injected += amount;
            }
            Event::Crash(node) => {
                let n = node % self.nodes.len();
                self.crashed[n] = true; // tokens stay held; the node just stops acting
            }
            Event::Heal(node) => {
                let n = node % self.nodes.len();
                self.crashed[n] = false;
            }
        }
    }
    fn check_invariant(&self) -> Result<(), String> {
        let expected = self.initial + self.injected;
        if self.total() != expected {
            return Err(format!("tokens {} != expected {}", self.total(), expected));
        }
        Ok(())
    }
    /// Replay from scratch: the same event list must reproduce the same state.
    fn replay(&self) -> Sim {
        let mut r = Sim::new(self.nodes.len(), self.initial);
        for e in &self.events {
            r.run_event(e.clone());
        }
        r
    }
}

/// Failure minimization: shrink to the shortest prefix that still fails.
/// The minimized prefix is always a prefix of the original.
fn minimize(events: &[Event], fails_at: impl Fn(&[Event]) -> bool) -> Vec<Event> {
    for end in 1..=events.len() {
        if fails_at(&events[..end]) {
            return events[..end].to_vec();
        }
    }
    Vec::new()
}

#[test]
fn seeded_runs_replay_identically() {
    for run in 0..20u64 {
        let mut rng = Lcg(run.wrapping_mul(0x9e3779b97f4a7c15).wrapping_add(11));
        let nodes = 2 + rng.pick(4) as usize;
        let mut sim = Sim::new(nodes, 6);
        for _ in 0..60 {
            let e = match rng.pick(3) {
                0 => Event::Inject(1 + rng.pick(3) as usize),
                1 => Event::Crash(rng.pick(nodes as u64) as usize),
                _ => Event::Heal(rng.pick(nodes as u64) as usize),
            };
            sim.run_event(e);
            sim.check_invariant().unwrap_or_else(|e| panic!("run {run}: {e}"));
        }
        let again = sim.replay();
        assert_eq!(sim.nodes, again.nodes);
        assert_eq!(sim.crashed, again.crashed);
        assert_eq!(sim.events, again.events);
        again.check_invariant().unwrap();
    }
}

#[test]
fn invariant_violation_is_caught_not_swallowed() {
    let mut sim = Sim::new(3, 4);
    sim.check_invariant().unwrap();
    // Corrupt the state directly: the invariant must notice.
    sim.nodes[0] += 1;
    assert!(sim.check_invariant().is_err());
    // A lost token is an error too.
    let mut sim2 = Sim::new(3, 4);
    sim2.nodes[1] = 0;
    assert!(sim2.check_invariant().is_err());
}

#[test]
fn minimization_keeps_the_shortest_failing_prefix() {
    // A failure that only appears at step 4 minimizes to exactly step 4.
    let events = vec![
        Event::Heal(0), Event::Heal(1), Event::Heal(2), Event::Crash(0), Event::Heal(0),
    ];
    let fails = |es: &[Event]| es.last() == Some(&Event::Crash(0)) && es.len() >= 4;
    let m = minimize(&events, fails);
    assert_eq!(m, &events[..4]);
    // No failing prefix: the minimized result is empty, and that is a fact.
    let none = minimize(&events, |_| false);
    assert!(none.is_empty());
    // The minimized prefix is a prefix of the original.
    assert!(events.starts_with(&m));
}

#[test]
fn crashes_park_tokens_without_losing_them() {
    let mut sim = Sim::new(2, 5);
    let before = sim.total();
    sim.run_event(Event::Crash(0));
    sim.run_event(Event::Heal(0));
    assert_eq!(sim.total(), before);
    assert!(sim.crashed.iter().all(|c| !*c));
}