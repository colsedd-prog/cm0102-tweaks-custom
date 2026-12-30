//! `status_tags_fix`: at some window sizes the squad screen's position view draws a status (Unh, Wnt, Bid, Abs) as an
//! empty square, because the text is wider than its column. The column takes some width from the name beside it, and
//! the tags the exe spells with a trailing space ("Unh ") lose the space.

use super::*;

const AREA: usize = 0x55fba0;
const CALLS: [usize; 6] = [0x45a106, 0x45a44d, 0x45a622, 0x45a87b, 0x45ab26, 0x45ae41];
const TAGS: [(usize, &[u8]); 5] = [(0x98e8e0, b"Fut "), (0x98e8e8, b"Unh "), (0x98e8f0, b"Bos "), (0x98e8f8, b"Ret "), (0x98e97c, b"Tir ")];

/// (the game's table, our widened copy). The game's tables can sit in read-only memory (writing there crashed a modded
/// exe), so they are never changed; each distinct table gets one copy, kept for as long as the game runs.
static mut COPIES: Vec<(Vec<u8>, &'static mut [u8])> = Vec::new();

/// In a layout of repeated (pick, status, name, position) columns, gives the status column part of the name's width.
fn widen(weights: &mut [u8]) -> bool {
    let groups = weights.len() / 4;
    if groups < 2 {
        return false;
    }
    let same = |i: usize| (1..groups).all(|g| weights[g * 4 + i] == weights[i]);
    if !(same(0) && same(1) && same(2)) {
        return false;
    }
    let (status, name) = (weights[1] as u32, weights[2] as u32);
    if status == 0 || name < status * 4 {
        return false;
    }
    let extra = (status / 2).max(1) as u8;
    for g in 0..groups {
        weights[g * 4 + 1] += extra;
        weights[g * 4 + 2] -= extra;
    }
    true
}

#[allow(clippy::type_complexity)]
unsafe extern "thiscall" fn area(this: usize, x1: usize, y1: usize, x2: usize, y2: usize, columns: usize, weights: *mut u8, rows: usize, a: usize, b_: usize, c: usize, e: usize) -> usize {
    let original: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, *mut u8, usize, usize, usize, usize, usize) -> usize =
        core::mem::transmute(AREA);
    let count = columns & 0xff;
    let mut weights = weights;
    if !weights.is_null() && (8..=32).contains(&count) {
        let list = core::slice::from_raw_parts(weights, count);
        let copies = &mut *core::ptr::addr_of_mut!(COPIES);
        if let Some((_, copy)) = copies.iter_mut().find(|(game, _)| game == list) {
            weights = copy.as_mut_ptr();
        } else {
            let mut wide = list.to_vec();
            if copies.len() < 32 && widen(&mut wide) {
                registro::linha(&format!("status_tags_fix: squad columns {list:?} -> {wide:?}"));
                let copy: &'static mut [u8] = Box::leak(wide.into_boxed_slice());
                weights = copy.as_mut_ptr();
                copies.push((list.to_vec(), copy));
            }
        }
    }
    original(this, x1, y1, x2, y2, columns, weights, rows, a, b_, c, e)
}

pub(crate) unsafe fn instalar() {
    let path = std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).unwrap_or_else(|_| "tweaks.cfg".into());
    let Ok(bytes) = std::fs::read(path) else { return };
    let on = String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|l| l.split('#').next()?.split_once('='))
        .any(|(k, v)| k.trim() == "status_tags_fix" && v.trim() == "on");
    if !on {
        return;
    }
    for (at, text) in TAGS {
        if core::slice::from_raw_parts(at as *const u8, 4) == text {
            let space = (at + 3) as *mut u8;
            let mut old = 0u32;
            crate::VirtualProtect(space as *mut c_void, 1, 0x40, &mut old);
            *space = 0;
            crate::VirtualProtect(space as *mut c_void, 1, old, &mut old);
        }
    }
    for at in CALLS {
        if chamada::vai_para(at, AREA) {
            chamada::trocar(at, area as *const () as usize);
        }
    }
    registro::linha("status_tags_fix: on");
}
