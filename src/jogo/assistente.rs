//! `assistant_button`: the squad screen's Clear Squad button becomes an "Assistant" drop-down with Pick best team,
//! Pick most match-fit team, Pick under-21 team and Clear squad. The idea and the way of choosing follow the CM 01/02
//! Bosman Edition: the best assignment of the squad to the manager's active tactic, by the key attributes of each
//! position times how well the player fits it.

use super::*;

const CLEAR_CALL: usize = 0x458ad0; // the Clear Squad button's call of 0x8040a0
const CELL_BUTTON: usize = 0x8040a0;
const INPUT: usize = 0x4671f0;
const INPUT_BYTES: [u8; 8] = [0x6a, 0xff, 0x64, 0xa1, 0, 0, 0, 0];
const CLEAR_ID: usize = 0x25;
const PICK_ID: usize = 0x60;
const SLOTS: usize = 11;
const MAX_SUBS: usize = 9;
const STAFF_COUNT: usize = 0xae2364;
const TODAY: usize = 0xae2c90;

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut ON: bool = false;
static mut PREVIOUS: usize = 0;

unsafe fn read() {
    let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() else { return };
    ON = pairs.iter().any(|(k, v)| k == "assistant_button" && v == "on");
}

/// A value of the current screen (0 club, 1 team, 4 tab, 7 view flags).
unsafe fn node(n: usize) -> usize {
    let f: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x7ff010usize);
    f(0xb74450, n)
}

unsafe fn display() -> usize {
    d(0xb74c4c + 0x300 * w(0xb77c7a) as usize)
}

#[allow(clippy::type_complexity)]
type Button = unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8, usize, usize) -> usize;

unsafe extern "thiscall" fn clear_button(this: usize, area: usize, col: usize, row: usize, style: usize, colour: usize, flags: usize, font: usize, text_colour: usize, text: *const u8, id: usize, data: usize) -> usize {
    let original: Button = core::mem::transmute(CELL_BUTTON);
    read();
    if !ON || id != CLEAR_ID || node(7) & 0x800 != 0 {
        return original(this, area, col, row, style, colour, flags, font, text_colour, text, id, data);
    }
    let button = original(this, area, col, row, style, colour, flags, font, text_colour, b"Assistant\0".as_ptr(), 0, 0);
    #[allow(clippy::type_complexity)]
    let new_area: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        core::mem::transmute(0x55fba0usize);
    let popup = new_area(display(), 0, 0, 0, 0, 0, 0, 0, 0, 0x130, w(0xae31aa) as u16 as usize, button & 0xffff) & 0xffff;
    if popup == 0xffff {
        return button;
    }
    #[allow(clippy::type_complexity)]
    let item: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8, usize, usize, usize, usize) -> usize =
        core::mem::transmute(0x55f990usize);
    let add = |label: &'static [u8], id: usize, data: usize| {
        item(display(), 2, 0, 0, 0, 0, 0, 0, 0x10, w(0xae31aa) as u16 as usize, w(0xaebdec) as u16 as usize, 1, 1,
            w(0xaebdea) as u16 as usize, label.as_ptr(), 0, id, data, popup);
    };
    add(b"Pick best team\0", PICK_ID, 1);
    add(b"Pick most match-fit team\0", PICK_ID, 2);
    add(b"Pick under-21 team\0", PICK_ID, 3);
    add(b"Clear squad\0", CLEAR_ID, data);
    button
}

struct Candidate {
    staff: usize,
    sheet: usize,
    condition: i32,
    age: i32,
    attributes: [u8; 32],
}

// attribute numbers of the game's getter 0x5431e0
const KEYS: [&[usize]; 8] = [
    &[14, 24, 3, 23, 17],       // GK
    &[28, 19, 15, 23, 27, 17],  // central defender
    &[28, 19, 21, 23, 8],       // full back
    &[28, 23, 22, 29, 31],      // defensive midfielder
    &[22, 9, 29, 31, 30],       // central midfielder
    &[8, 11, 21, 22, 30],       // wide midfielder
    &[22, 7, 9, 30, 13],        // attacking midfielder
    &[12, 20, 4, 30, 21],       // forward
];

/// (how well he fits the slot, 0 to 20, and the position bit that counts).
unsafe fn fit(c: &Candidate, mask: u16) -> (i32, u16) {
    let r = |i: usize| b(c.sheet + 0xf + i) as i32;
    let (mut position, mut bit) = (0, 0u16);
    for i in 0..7 {
        if mask & (1 << i) != 0 && r(i) > position {
            position = r(i);
            bit = 1 << i;
        }
    }
    let goal = mask & 1 != 0;
    if !goal && mask & 0x880 != 0 && mask & 0xc != 0 && r(7) > position {
        position = r(7); // wing back
        bit = if mask & 4 != 0 { 4 } else { 8 };
    }
    let side = if goal { 20 } else if mask & 0x80 != 0 { r(9) } else if mask & 0x800 != 0 { r(8) } else if mask & 0x700 != 0 { r(10) } else { 20 };
    (position.min(side), bit)
}

/// The player's worth in a slot; the order: a goalkeeper slot only takes goalkeepers, a fit under 10 comes after
/// every fit of 10 or more, and a player outside the preferred group after everyone in it.
unsafe fn weight(c: &Candidate, preferred: bool, mask: u16) -> i64 {
    const OUT: i64 = 1_000_000;
    const LOW: i64 = OUT * 21;
    if mask & 1 != 0 && b(c.sheet + 0xf) < 10 {
        return -LOW * 21;
    }
    let (f, bit) = fit(c, mask);
    let wide = mask & 0x880 != 0;
    let role = match bit {
        1 => 0,
        2 => 1,
        4 => if wide { 2 } else { 1 },
        8 => 3,
        16 => if wide { 5 } else { 4 },
        32 => 6,
        _ => 7,
    };
    let sum: i64 = KEYS[role].iter().map(|&k| c.attributes[k] as i64).sum();
    let value = sum * f as i64 * 60 / KEYS[role].len() as i64;
    value - if f < 10 { LOW } else { 0 } - if preferred { 0 } else { OUT }
}

/// The assignment of rows to columns with the highest total (Hungarian method); rows <= columns.
fn best_assignment(weights: &[Vec<i64>], columns: usize) -> Vec<usize> {
    let rows = weights.len();
    let (mut u, mut v) = (vec![0i64; rows + 1], vec![0i64; columns + 1]);
    let (mut p, mut way) = (vec![0usize; columns + 1], vec![0usize; columns + 1]);
    for i in 1..=rows {
        p[0] = i;
        let mut j0 = 0;
        let (mut low, mut used) = (vec![i64::MAX; columns + 1], vec![false; columns + 1]);
        loop {
            used[j0] = true;
            let (i0, mut j1, mut delta) = (p[j0], 0, i64::MAX);
            for j in 1..=columns {
                if used[j] {
                    continue;
                }
                let current = -weights[i0 - 1][j - 1] - u[i0] - v[j];
                if current < low[j] {
                    low[j] = current;
                    way[j] = j0;
                }
                if low[j] < delta {
                    delta = low[j];
                    j1 = j;
                }
            }
            for j in 0..=columns {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    low[j] = low[j].saturating_sub(delta);
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        while j0 != 0 {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
        }
    }
    let mut chosen = vec![usize::MAX; rows];
    for j in 1..=columns {
        if p[j] != 0 {
            chosen[p[j] - 1] = j - 1;
        }
    }
    chosen
}

unsafe fn candidates(club: usize, fixture: usize) -> Vec<Candidate> {
    let injury: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(0x62c400usize);
    let condition: unsafe extern "thiscall" fn(usize, usize, u32) -> u32 = core::mem::transmute(0x62c590usize);
    let away: unsafe extern "thiscall" fn(usize, usize, usize, usize, u32, u32) -> usize = core::mem::transmute(0x7757d0usize);
    let eligible: unsafe extern "C" fn(usize, usize, usize, usize) -> u32 = core::mem::transmute(0x45cbe0usize);
    let attribute: unsafe extern "C" fn(usize, usize) -> u32 = core::mem::transmute(0x5431e0usize);
    let mut list = Vec::new();
    for i in 0..50 {
        let staff = d(club + 0xd7 + 4 * i);
        if staff < 0x10000 || d(staff + 0x61) < 0x10000 || d(staff) >= d(STAFF_COUNT) {
            continue;
        }
        if injury(d(0xb63d28), staff) & 0xff == 2 || away(d(0xb74318), staff, TODAY, club, 0, 0) != 0 {
            continue;
        }
        if fixture != 0 && eligible(staff, fixture, club, TODAY) & 0xff == 0 {
            continue;
        }
        let mut attributes = [0u8; 32];
        for k in 1..32 {
            attributes[k] = (attribute(staff, k) & 0xff).min(20) as u8;
        }
        list.push(Candidate {
            staff,
            sheet: d(staff + 0x61),
            condition: condition(d(0xb63d28), staff, 1) as u16 as i16 as i32,
            age: w(staff + 0x18) as i32,
            attributes,
        });
    }
    list
}

/// kind 1 best team, 2 most match-fit, 3 under-21. Returns how many were picked.
unsafe fn pick(club: usize, team: usize, kind: usize) -> usize {
    let manager = d(club + 0xcf);
    if manager < 0x10000 {
        return 0;
    }
    let tactic_of: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x5fbd00usize);
    let tactic = tactic_of(d(0xb63c98), manager);
    if tactic < 0x10000 {
        return 0;
    }
    let fixture = if team == 0 { volta::next_fixture(club) } else { 0 };
    let subs = if fixture != 0 { (b(fixture + 0x4d) as u8 & 0xf) as usize } else { 5 }.min(MAX_SUBS);
    const BENCH: [u16; MAX_SUBS] = [0x1, 0x4, 0x10, 0x10, 0x40, 0x10, 0x4, 0x40, 0x10];
    let masks: Vec<u16> = (0..SLOTS + subs).map(|s| if s < SLOTS { w(tactic + 0x12d + 2 * s) as u16 } else { BENCH[s - SLOTS] }).collect();
    let mut all = candidates(club, fixture);
    all.sort_by_key(|c| -c.condition);
    let mut count = 0;
    let mut keeper = false;
    let preferred: Vec<bool> = all
        .iter()
        .map(|c| {
            let yes = match kind {
                2 => {
                    let goalkeeper = b(c.sheet + 0xf) >= 15;
                    let yes = c.condition >= 90 || count < masks.len() || (goalkeeper && !keeper);
                    keeper |= yes && goalkeeper;
                    yes
                }
                3 => c.age < 21,
                _ => true,
            };
            count += yes as usize;
            yes
        })
        .collect();
    // the eleven first, then the substitutes from who is left
    let mut team_of_slot = vec![usize::MAX; masks.len()];
    let mut taken = vec![false; all.len()];
    for range in [0..SLOTS, SLOTS..masks.len()] {
        if range.is_empty() {
            continue;
        }
        let free: Vec<usize> = (0..all.len()).filter(|&i| !taken[i]).collect();
        let columns = free.len() + range.len(); // the extra columns mean "leave empty"
        let weights: Vec<Vec<i64>> = range
            .clone()
            .map(|s| (0..columns).map(|k| if k < free.len() { weight(&all[free[k]], preferred[free[k]], masks[s]) } else { -1_000_000_000 }).collect())
            .collect();
        for (row, k) in best_assignment(&weights, columns).into_iter().enumerate() {
            if k < free.len() && weights[row][k] > -1_000_000_000 / 3 {
                team_of_slot[range.start + row] = free[k];
                taken[free[k]] = true;
            }
        }
    }
    // store it as the club's selection
    let selection = d(0xde1d08);
    let clear: unsafe extern "thiscall" fn(usize, usize, usize, u32, u32) = core::mem::transmute(0x896fe0usize);
    let set: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize) = core::mem::transmute(0x896a90usize);
    let value: unsafe extern "C" fn(usize, u32, usize) -> u32 = core::mem::transmute(0x6e1cf0usize);
    let captain: unsafe extern "thiscall" fn(usize, usize, usize, usize) = core::mem::transmute(0x897760usize);
    clear(selection, club, team, 0, 1);
    clear(selection, club, team, 0, 0);
    let (mut picked, mut best) = (0, None::<(i16, usize)>);
    for (slot, &i) in team_of_slot.iter().enumerate() {
        if i == usize::MAX {
            continue;
        }
        set(selection, club, slot, all[i].staff, team);
        picked += 1;
        if slot < SLOTS {
            let v = value(all[i].staff, 0, club) as u16 as i16;
            if best.map_or(true, |(top, _)| v > top) {
                best = Some((v, slot));
            }
        }
    }
    if let Some((_, slot)) = best {
        captain(selection, club, slot, team);
    }
    picked
}

/// The club screens' input (cdecl, the widget index).
unsafe extern "C" fn input(index: i32) -> i32 {
    let i = index as i16;
    if i >= 0 && node(4) == 1 {
        let widget = display() + 0xba966 + i as usize * 0x18c;
        if w(widget) as u16 as usize == PICK_ID {
            let kind = d(widget + 0x40);
            if (1..=3).contains(&kind) {
                let picked = pick(node(0), node(1), kind);
                registro::linha(&format!("assistant: picked {picked} players (choice {kind})"));
                return -11; // build the screen again
            }
        }
    }
    let previous: unsafe extern "C" fn(i32) -> i32 = core::mem::transmute(PREVIOUS);
    previous(index)
}

pub(crate) unsafe fn instalar() {
    let off = || registro::linha("assistant_button: the squad screen differs from 3.9.68; off");
    if !chamada::vai_para(CLEAR_CALL, CELL_BUTTON) {
        return off();
    }
    match origem::trampolim(INPUT, &INPUT_BYTES, input as *const () as usize) {
        Some(t) => PREVIOUS = t,
        None => return off(),
    }
    chamada::trocar(CLEAR_CALL, clear_button as *const () as usize);
    read();
}
