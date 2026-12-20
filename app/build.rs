fn main() {
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        // wasm-bindgen needs the linker's TLS initializer and layout when a
        // second WASM instance attaches to the AudioWorklet's shared memory.
        for symbol in [
            "__wasm_init_tls",
            "__tls_size",
            "__tls_align",
            "__tls_base",
            "__stack_pointer",
        ] {
            println!("cargo:rustc-link-arg=--export={symbol}");
        }
    }
}
