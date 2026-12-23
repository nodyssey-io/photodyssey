fn main() {
    // The migrations are embedded in the binary, so a new one must trigger a rebuild.
    println!("cargo:rerun-if-changed=migrations");
}
