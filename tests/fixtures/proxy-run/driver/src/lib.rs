//! Plays the host of the fixture guest: makes sessions, gives one a counter, calls a method of one,
//! lends one and moves one back, uses the guest's own counter, and drops the others.
mod bindings {
    wit_bindgen::generate!({
        path: ["../../proxy/deps/host.wit", "../../proxy/deps/guest.wit", "wit"],
        world: "test:driver/driver",
        generate_all,
    });
}
use bindings::test::guest::api::{self, Session};
use bindings::test::guest::tally;
use bindings::test::host::types::Counter;

struct Driver;
impl bindings::Guest for Driver {
    fn run() {
        let a = Session::new("a");
        let b = api::begin(Counter::new(5));
        // Calls a method of `b`, lends `b`, then moves a new session back to the guest.
        assert_eq!(b.name(), "begun");
        assert_eq!(api::peek(&b), "begun");
        assert_eq!(api::end(Session::new("c")), "c");
        // The guest's own `counter`, live while `b` holds the host's.
        let t = tally::Counter::new(3);
        assert_eq!(t.get(), 3);
        drop(t);
        drop(a);
        drop(b);
    }
}
bindings::export!(Driver with_types_in bindings);
