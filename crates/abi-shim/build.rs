fn main() {
    // The shim uses static storage and never holds a stack across a guest
    // call. Reserve one page for Rust frames instead of the linker default.
    if std::env::var("TARGET").as_deref() == Ok("wasm32-unknown-unknown") {
        println!("cargo:rustc-cdylib-link-arg=-zstack-size=65536");
    }
}
