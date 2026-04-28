fn main() {
    #[cfg(target_os = "macos")]
    add_swift_runtime_rpath();

    tauri_build::build()
}

#[cfg(target_os = "macos")]
fn add_swift_runtime_rpath() {
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
