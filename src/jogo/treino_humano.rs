//! `training_load_human` and `condition_human`: the training workload and the condition of the human managers' squads.
//! AI clubs are never touched.
//!
//! The game keeps a 31-byte fitness record per person (`[[0xb63d28]] + 31 * id`): +8 match fitness, +0xa condition
//! (10000 = full), +0xc accumulated fatigue, +0xe current injury (-1 none), +0x1e training load. The load comes from the
//! schedule's intensities and only drives the daily recovery and the training injuries; attribute progress is computed
//! from the schedule itself, so changing the byte does not change the training gains.
//!
//! - training_load_human = N (0 to 100): written before the daily injury update. Under 20 there are no training
//!   injuries; 0 is what the empty (Gk) group gives. AI clubs train at 50.
//! - condition_human = full: after the daily update, every squad player who is not injured has full fitness and
//!   condition and no fatigue. Condition still drops during a match.

use super::*;

const CALLS: [usize; 2] = [0x5cca87, 0x5cd9b5]; // the two calls of Injury::daily_update
const DAILY: usize = 0x62b7b0;

static mut LOAD: Option<u8> = None;
static mut FULL: bool = false;

/// The fitness records of every player in a human manager's club squad (the managers are the last 16 staff).
unsafe fn each_record(mut f: impl FnMut(usize)) {
    let (staff, count, injury) = (d(0xae23bc), d(0xae2364), d(0xb63d28));
    if staff == 0 || injury == 0 || d(injury) == 0 || count < 16 {
        return;
    }
    for manager in (count - 16)..count {
        let club = d(staff + 0x6e * manager as usize + 0x39) as usize;
        if club < 0x10000 {
            continue;
        }
        for slot in 0..50 {
            let person = d(club + 0xd7 + 4 * slot) as usize;
            if person < 0x10000 {
                continue;
            }
            let id = d(person);
            if id < count && d(person + 0x61) != 0 {
                f(d(injury) as usize + 31 * id as usize);
            }
        }
    }
}

unsafe extern "thiscall" fn daily(injury: usize) {
    if let Some(load) = LOAD {
        each_record(|r| *((r + 0x1e) as *mut u8) = load);
    }
    let original: unsafe extern "thiscall" fn(usize) = core::mem::transmute(DAILY);
    original(injury);
    if FULL {
        each_record(|r| {
            if core::ptr::read_unaligned((r + 0xe) as *const i32) == -1 {
                core::ptr::write_unaligned((r + 8) as *mut i16, 10000);
                core::ptr::write_unaligned((r + 0xa) as *mut i16, 10000);
                if core::ptr::read_unaligned((r + 0xc) as *const i16) > 0 {
                    core::ptr::write_unaligned((r + 0xc) as *mut i16, 0);
                }
            }
        });
    }
}

pub(crate) unsafe fn instalar() {
    let path = std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).unwrap_or_else(|_| "tweaks.cfg".into());
    let Ok(text) = std::fs::read_to_string(path) else { return };
    for (k, v) in text.lines().filter_map(|l| l.split('#').next()?.split_once('=')) {
        match k.trim() {
            "training_load_human" => LOAD = v.trim().parse::<u8>().ok().map(|n| n.min(100)),
            "condition_human" => FULL = v.trim() == "full",
            _ => {}
        }
    }
    if LOAD.is_none() && !FULL {
        return;
    }
    if !CALLS.iter().all(|&at| chamada::vai_para(at, DAILY)) {
        return registro::linha("training_load_human, condition_human: the daily injury update differs from 3.9.68; both off");
    }
    for at in CALLS {
        chamada::trocar(at, daily as *const () as usize);
    }
    registro::linha(&format!("training: human load {}, condition {}", LOAD.map_or("original".into(), |n| n.to_string()), if FULL { "full" } else { "original" }));
}
