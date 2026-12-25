//! One test for each target: a test that needs a process of its target runs on
//! that platform, and says on each other why it did not.

use std::sync::atomic::{AtomicUsize, Ordering};

use vibra_build::{Target, native_target};

use crate::linked::not_run;

/// Writes a test as one for each target, in a module of its name:
///
/// ```text
/// on_each_target! {
///     /// What it holds.
///     #[test]
///     fn it_holds() { … }
/// }
/// ```
///
/// is `it_holds::windows_x64`, `it_holds::linux_x64`, and
/// `it_holds::macos_arm64`. The body runs in the one of the host's target, and
/// each other prints `NOT RUN` with the reason, which is no pass of its target.
macro_rules! on_each_target {
    ($(#[$attribute:meta])* fn $name:ident() $body:block) => {
        mod $name {
            #[allow(unused_imports)]
            use super::*;

            fn body() $body

            $(#[$attribute])*
            fn windows_x64() {
                crate::on_target::on(vibra_build::Target::WINDOWS_X64, body);
            }

            $(#[$attribute])*
            fn linux_x64() {
                crate::on_target::on(vibra_build::Target::LINUX_X64, body);
            }

            $(#[$attribute])*
            fn macos_arm64() {
                crate::on_target::on(vibra_build::Target::MACOS_ARM64, body);
            }
        }
    };
}
pub(crate) use on_each_target;

/// Runs `test` when this host links for `target`, and prints why it did not
/// when it does not.
pub(crate) fn on(target: Target, test: fn()) {
    match native_target() {
        Ok(host) if host == target => test(),
        Ok(host) => not_run(&format!(
            "an executable for `{}` runs on its own platform, and this host is `{}`",
            target.triple(),
            host.triple()
        )),
        Err(reason) => not_run(reason),
    }
}

/// The body runs for the target of the host and for no other.
#[test]
fn a_test_runs_for_the_target_of_the_host_alone() {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let count = || {
        RUNS.fetch_add(1, Ordering::Relaxed);
    };
    for profile in vibra_build::PROFILES {
        let before = RUNS.load(Ordering::Relaxed);
        on(profile.target, count);
        let ran = RUNS.load(Ordering::Relaxed) - before;
        let expected = usize::from(native_target() == Ok(profile.target));
        assert_eq!(ran, expected, "{}", profile.target.triple());
    }
}
