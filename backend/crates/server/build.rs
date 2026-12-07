// Rebuild when the `GIT_SHA` build arg changes, since it is baked in with `option_env!`.
fn main() {
    println!("cargo::rerun-if-env-changed=GIT_SHA");
}
