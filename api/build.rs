//! Leaves the debug sign-in out of the server unless someone asks for it on their own computer.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(debug_login)");
    println!("cargo::rerun-if-env-changed=MIMIR_DEBUG_LOGIN");
    if std::env::var_os("MIMIR_DEBUG_LOGIN").is_none() {
        return;
    }
    // Wrangler says what it builds for. Anything but `wrangler dev` could go online.
    println!("cargo::rerun-if-env-changed=WRANGLER_COMMAND");
    let command = std::env::var("WRANGLER_COMMAND").unwrap_or_default();
    assert!(
        command == "dev",
        "The debug sign-in only works with `wrangler dev`. Unset MIMIR_DEBUG_LOGIN."
    );
    println!("cargo::rustc-cfg=debug_login");
}
