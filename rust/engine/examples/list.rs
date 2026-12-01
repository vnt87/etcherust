//! Lists the disks the way the app sees them: `cargo run --example list` in rust/engine.
fn main() {
    match etcherust_engine::win::list_disks() {
        Ok(disks) => {
            for d in disks {
                println!(
                    "disk {}  size {} bytes  removable {}  system {}  target {}  volumes {:?}  name {:?}",
                    d.number, d.size, d.removable, d.holds_system, d.is_target(), d.volumes, d.model
                );
            }
        }
        Err(e) => eprintln!("list failed: {e}"),
    }
}
