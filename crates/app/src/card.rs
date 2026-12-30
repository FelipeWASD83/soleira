//! Asks for a graphics card in a thread of its own: see `soleira_glass::card` for why.
use crate::ears::{Event, Mouth};
use soleira_glass::card::Order;
use soleira_glass::monitor::Monitor;
use std::time::Instant;

/// The answer comes as [`Event::Card`].
pub fn prepare(m: &Monitor, mouth: Mouth) {
    let (order, luid) = (Order::of(m), m.luid);
    std::thread::spawn(move || {
        let start = Instant::now();
        let made = order.make();
        crate::log(&format!("a card in {} ms: {made:?}", start.elapsed().as_millis()));
        mouth.say(Event::Card(luid, made.map_err(|e| e.to_string())));
    });
}
