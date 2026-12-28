// Build twice with rustc -O, once with --cfg bridge and -L native=WORKER.
// Force the loader to resolve the real runtime import without executing it.
#[cfg(bridge)]
#[link(name = "vibra_nexus_bridge.dll")]
unsafe extern "C" {
    fn vibra_dev_launch(program: *const ()) -> i32;
}
fn main() {
    #[cfg(bridge)]
    std::hint::black_box(vibra_dev_launch as *const ());
}
