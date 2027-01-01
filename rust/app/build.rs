//! Puts the icon, the version and the manifest into WizLab.exe; pack/make_windows.sh makes that file and names it here.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=WIZLAB_RES");
    if let Ok(res) = std::env::var("WIZLAB_RES") {
        println!("cargo:rustc-link-arg-bins={res}");
    }
}
