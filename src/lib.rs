//! Deterministic virtual time. Equal-time events use insertion order.
use std::collections::BTreeMap;
pub struct Network<T> {
    now: u64,
    order: u64,
    seed: u64,
    events: BTreeMap<(u64, u64), T>,
}
impl<T> Network<T> {
    pub fn new(seed: u64) -> Self {
        Self {
            now: 0,
            order: 0,
            seed,
            events: BTreeMap::new(),
        }
    }
    pub fn now(&self) -> u64 {
        self.now
    }
    pub fn schedule(&mut self, delay: u64, event: T) {
        self.order = self.order.checked_add(1).unwrap();
        self.events
            .insert((self.now.checked_add(delay).unwrap(), self.order), event);
    }
    fn draw(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.seed >> 32
    }
    /// Bounded jitter with deterministic drops and duplication.
    pub fn send(&mut self, event: T)
    where
        T: Clone,
    {
        if self.draw() % 5 == 0 {
            return;
        }
        if self.draw() % 4 == 0 {
            let d = self.draw() % 30;
            self.schedule(d, event.clone())
        }
        let d = self.draw() % 30;
        self.schedule(d, event)
    }
}
impl<T> Iterator for Network<T> {
    type Item = (u64, T);
    fn next(&mut self) -> Option<Self::Item> {
        let ((at, _), msg) = self.events.pop_first()?;
        self.now = at;
        Some((at, msg))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use atto_gossip::{Beat, Membership};
    use atto_messaging::Window;
    #[test]
    fn stale_hints_and_acks() {
        for seed in 0..1024 {
            let mut n = Network::new(seed);
            let old = Beat {
                id: 1,
                incarnation: 1,
                seq: 1,
                addr: "127.0.0.1:7400".parse().unwrap(),
            };
            let new = Beat {
                incarnation: 2,
                ..old
            };
            let mut peers = Membership::default();
            assert!(peers.direct(1, old, 0));
            let mut w = Window::new(1, 1, 8);
            let a = w.reserve(1, 8).unwrap();
            assert!(w.settle(a));
            w.advance(2).unwrap();
            let b = w.reserve(2, 8).unwrap();
            for seq in 2..10 {
                n.send((Beat { seq, ..old }, a));
            }
            n.send((new, b));
            // Fair suffix after the network heals.
            n.schedule(30, (new, b));
            n.schedule(31, (old, a));
            let mut fresh = false;
            let mut released = false;
            for (now, (beat, ack)) in n {
                peers.tick(now, 10);
                let accepted = peers.direct(1, beat, now);
                if fresh && beat.incarnation == 1 {
                    assert!(!accepted)
                }
                fresh |= accepted && beat.incarnation == 2;
                assert_eq!(w.settle(ack), !released && ack == b);
                released |= ack == b;
                assert_eq!(w.available(), if released { (1, 8) } else { (0, 0) });
            }
            assert!(fresh && released);
            assert_eq!(peers.digest().next().unwrap().incarnation, 2);
        }
    }
    #[test]
    fn replay() {
        let run = || {
            let mut n = Network::new(42);
            for i in 0..100 {
                n.send(i)
            }
            n.collect::<Vec<_>>()
        };
        assert_eq!(run(), run());
    }
}
