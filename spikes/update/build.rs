fn main() {
    let version = std::env::var("SPIKE_VERSION").unwrap_or_else(|_| "0.1.0".into());
    println!("cargo:rustc-env=SPIKE_VERSION={version}");
    println!("cargo:rerun-if-env-changed=SPIKE_VERSION");
}
