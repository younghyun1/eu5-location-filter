//! Test-only gate for building headless renderers.
//!
//! Every simulator builds its own headless renderer, and creating a wgpu instance enters the
//! Vulkan loader. The loader is not safe to enter from several threads at once on every
//! driver: with the default parallel test threads the test process occasionally died with
//! SIGSEGV inside `vkEnumerateInstanceExtensionProperties`, two threads being in the loader
//! together. Creation is therefore serialized here; everything after it stays parallel.

use std::sync::Mutex;

/// Held while one test thread builds a renderer.
static CREATION: Mutex<()> = Mutex::new(());

/// Runs `create`, which builds a simulator or a headless renderer, while no other test thread
/// builds one.
pub(crate) fn serialized<T>(create: impl FnOnce() -> T) -> T {
    // The lock guards no data, so one left poisoned by a test that panicked is still usable.
    let _guard = match CREATION.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    create()
}
