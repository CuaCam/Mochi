//! Minimal single-threaded event bus. Producers push, the main loop drains once
//! per tick; there are no callbacks, so no re-entrancy and no hidden ordering.

use std::collections::VecDeque;

pub struct EventBus<E> {
    queue: VecDeque<E>,
    cap: usize,
}

impl<E> EventBus<E> {
    pub fn new(cap: usize) -> Self {
        Self { queue: VecDeque::new(), cap }
    }

    /// Queue an event; the oldest is dropped if a producer floods the bus.
    pub fn publish(&mut self, e: E) {
        if self.queue.len() >= self.cap {
            self.queue.pop_front();
        }
        self.queue.push_back(e);
    }

    pub fn drain(&mut self) -> Vec<E> {
        self.queue.drain(..).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifo_and_bounded() {
        let mut b = EventBus::new(3);
        for i in 0..5 {
            b.publish(i);
        }
        assert_eq!(b.drain(), vec![2, 3, 4]);
        assert!(b.is_empty());
    }
}
