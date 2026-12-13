//! The `doctor --fix` lock: exclusive while held, released on drop.

use super::*;
use std::error::Error;
use std::fs;

fn scratch(name: &str) -> io::Result<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("oxide-doctor-lock-{name}-{nanos}"));
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[test]
fn lock_file_exists_while_held_and_is_removed_on_drop() -> Result<(), Box<dyn Error>> {
    let home = scratch("drop")?;
    let lock_file = home.join(LOCK_FILE);
    let guard = DoctorLock::acquire(&home)?;
    let held = lock_file.is_file();
    drop(guard);
    let released = !lock_file.exists();
    let again = DoctorLock::acquire(&home)?;
    drop(again);
    fs::remove_dir_all(&home)?;
    if !held || !released {
        return Err("the doctor lock was not held and released as expected".into());
    }
    Ok(())
}
