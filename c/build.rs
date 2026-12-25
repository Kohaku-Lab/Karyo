//! The name under which a program looks for the library: the file, wherever it lies.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let name = match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => "-Wl,-install_name,@rpath/libkaryo_c.dylib",
        Ok("linux") => "-Wl,-soname,libkaryo_c.so",
        _ => return,
    };
    println!("cargo:rustc-cdylib-link-arg={name}");
}
