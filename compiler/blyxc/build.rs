fn main() {
    println!("cargo:rustc-env=BLYX_HOST_TARGET={}", std::env::var("TARGET").unwrap());
    println!("cargo:rerun-if-changed=build.rs");
}
