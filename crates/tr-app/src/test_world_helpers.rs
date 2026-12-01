//! The shared test-world builders — the ground + the furnished-room
//! fixtures the housing/town tests compose — plus the per-test scratch-dir
//! helper the disk-writing tests share.

use tr_core::tile::FLAG_ACTIVE;
use tr_core::Tile;
use tr_core::World;

/// A unique per-test scratch directory under the system temp dir:
/// `tr-test-<pid>-<name>`. The pid separates concurrent test binaries
/// (parallel gates in sibling worktrees), the name separates tests inside
/// one binary — pass the test's own slug so no two tests share a path.
/// The directory starts empty (a stale leftover is wiped first).
pub fn test_scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test scratch dir");
    dir
}

/// Best-effort cleanup for `test_scratch` — errors are ignored (a locked
/// or already-removed scratch dir must never fail a test).
pub fn remove_scratch(dir: &std::path::Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// Rewrites a `.trwld` payload written by the current writer (v19) as a
/// pre-v19 file: removes the v19 header's `GameMode` i32 (which sits at
/// `24 + name_len + 8`, right after the size block — `tr_core::save::write_world`'s
/// order) and sets the version field. The back-compat tests patch an older
/// version onto a current payload; without the removal the reader would take
/// the GameMode bytes as `spawn_x`.
pub fn downgrade_trwld_to(bytes: &mut Vec<u8>, version: u32) {
    let current = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    if current >= 19 {
        let name_len = u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize;
        let at = 24 + name_len + 8;
        bytes.drain(at..at + 4);
    }
    bytes[8..12].copy_from_slice(&version.to_le_bytes());
}

/// A 200x200 world with the dirt ground at y=120.
pub fn ground() -> World {
    let mut w = World::new("t".into(), 200, 200);
    for x in 0..200 {
        for y in 120..200 {
            let i = w.index(x, y);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
    }
    w
}

/// Builds a wooden room with the plank walls (27), a wood frame and the
/// furniture kinds listed on the floor.
pub fn build_furnished_room(w: &mut World, x0: i32, y0: i32, w_: i32, h: i32) {
    build_furnished_room_with(w, x0, y0, w_, h, &[15, 14, 4, 10]);
}

/// The furniture-variant overload.
pub fn build_furnished_room_with(
    w: &mut World,
    x0: i32,
    y0: i32,
    w_: i32,
    h: i32,
    furniture: &[u16],
) {
    for x in x0..x0 + w_ {
        for y in y0..y0 + h {
            let i = w.index(x, y);
            w.tiles[i].wall = 27;
        }
    }
    for x in x0..x0 + w_ {
        for y in [y0, y0 + h - 1] {
            let i = w.index(x, y);
            w.tiles[i] = Tile {
                kind: 9,
                frame_x: -1,
                frame_y: -1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
    }
    for y in y0..y0 + h {
        for x in [x0, x0 + w_ - 1] {
            let i = w.index(x, y);
            w.tiles[i] = Tile {
                kind: 9,
                frame_x: -1,
                frame_y: -1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
    }
    for (n, kind) in furniture.iter().enumerate() {
        let i = w.index(x0 + 1 + n as i32, y0 + h - 2);
        w.tiles[i] = Tile {
            kind: *kind,
            frame_x: 0,
            frame_y: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }
}
