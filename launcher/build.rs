// Якщо поклали assets/frostclient.jar, мод вшивається прямо в exe.
fn main() {
    println!("cargo:rustc-check-cfg=cfg(bundled_mod)");
    println!("cargo:rerun-if-changed=assets");
    if std::path::Path::new("assets/frostclient.jar").exists() {
        println!("cargo:rustc-cfg=bundled_mod");
    }
}
