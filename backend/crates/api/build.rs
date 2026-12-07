// `sqlx::migrate!` embeds backend/migrations; rebuild when a migration is added or changed.
fn main() {
    println!("cargo::rerun-if-changed=../../migrations");
}
