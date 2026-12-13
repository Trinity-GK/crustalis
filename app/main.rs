use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    // The runtime's worker threads get 2 MB of stack by default, which a debug build's request
    // futures can outgrow once enough modules add their hooks (a page save did). `cargo run` and
    // `cargo test` set 8 MB in .cargo/config.toml; this gives the binary the same when it runs on
    // its own (the e2e servers, Docker). An explicit `RUST_MIN_STACK` still wins.
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        // SAFETY: nothing else runs yet; no thread has been spawned.
        unsafe { std::env::set_var("RUST_MIN_STACK", "8388608") };
    }

    // Heroku, Railway, Render, Fly, Cloud Run and most other platforms say which port to listen on
    // with `PORT` and expect every interface; the server reads `SERVER_PORT` and `SERVER_HOST`.
    // Explicit `SERVER_*` settings still win.
    if let Ok(port) = std::env::var("PORT") {
        for (name, value) in [("SERVER_PORT", port.as_str()), ("SERVER_HOST", "0.0.0.0")] {
            if std::env::var_os(name).is_none() {
                // SAFETY: nothing else runs yet; the async runtime and its threads start inside `run`.
                unsafe { std::env::set_var(name, value) };
            }
        }
    }

    // A showcase runs on its own fake data with the settings that could reach anything real
    // overridden (src/support/showcase.rs).
    if let Err(message) = app::support::showcase::prepare() {
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }

    app::configure().run()
}
