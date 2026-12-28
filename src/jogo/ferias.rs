//! `holiday_*`: extra rules for what the assistant does while a human manager is on holiday. All off by default. The
//! set of rules follows the holiday options of the CM 01/02 Bosman Edition; the code is our own.
//!
//! - holiday_keep_squad: the assistant does not move players between the first team and the reserves.
//! - holiday_sell_listed_only: with "reject offers below asking price", a bid for an unlisted player is rejected too.
//! - holiday_reject_below_asking: makes that setting reject a bid under the asking price (the original lets the
//!   computer answer, which accepts bids down to about 70%).
//! - holiday_loan_listed: a loan request for a player on your loan list is accepted.
//! - holiday_stop_national: the holiday ends when your national squad has to be picked.
//! - holiday_job_level, holiday_job_region: "apply for manager position" only applies to some clubs.

use super::*;

const HUMANS: usize = 0xb63c98;

static mut KEEP_SQUAD: bool = false;
static mut SELL_LISTED: bool = false;
static mut BELOW_ASKING: bool = false;
static mut LOAN_LISTED: bool = false;
static mut STOP_NATIONAL: bool = false;
static mut JOB_LEVEL: i16 = 0;
static mut JOB_REGION: u8 = 0; // 0 any, 1 to 14 a nation region, 255 all of Europe

unsafe fn is_human(club: usize, ignore_holiday: u32) -> bool {
    let f: unsafe extern "C" fn(usize, u32, u32, usize, u32) -> u32 = core::mem::transmute(0x600a50usize);
    club >= 0x10000 && f(club, ignore_holiday, 1, 0, 0) != 0
}

unsafe fn manager_of(club: usize) -> usize {
    let f: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(0x53ca90usize);
    f(club)
}

unsafe fn manager_on_holiday(manager: usize) -> bool {
    let f: unsafe extern "thiscall" fn(usize, usize) -> u32 = core::mem::transmute(0x5fd210usize);
    manager >= 0x10000 && f(d(HUMANS) as usize, manager) & 0xff != 0
}

unsafe fn club_on_holiday(club: usize) -> bool {
    // +0xc of the human manager object: how many are on holiday
    club >= 0x10000 && d(d(HUMANS) as usize + 0xc) != 0 && is_human(club, 1) && manager_on_holiday(manager_of(club))
}

/// The holiday setting `index` of a manager: 0 transfer offers, 3 use the current team selection.
unsafe fn setting(index: u32, manager: usize) -> u8 {
    let f: unsafe extern "thiscall" fn(usize, u32, usize) -> u32 = core::mem::transmute(0x5fea50usize);
    f(d(HUMANS) as usize, index, manager) as u8
}

unsafe fn listed(player: usize) -> bool {
    let f: unsafe extern "C" fn(usize, usize) -> u32 = core::mem::transmute(0x5444a0usize);
    f(player, d(player + 0x39) as usize) != 0
}

// ---- squad moves ----

/// move_to_first_team / move_to_reserves (thiscall, player, club, ret 8), as the assistant calls them.
unsafe extern "thiscall" fn to_first(cm: usize, player: usize, club: usize) -> u32 {
    if club_on_holiday(club) {
        return 0;
    }
    let f: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(0x4cc0b0usize);
    f(cm, player, club)
}

unsafe extern "thiscall" fn to_reserves(cm: usize, player: usize, club: usize) -> u32 {
    if club_on_holiday(club) {
        return 0;
    }
    let f: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(0x4cc0f0usize);
    f(cm, player, club)
}

/// toggle_squad_placement (thiscall, player, club, &new club, ret 0xc), from the after-match update.
unsafe extern "thiscall" fn toggle(cm: usize, player: usize, club: usize, out: *mut usize) -> u32 {
    if club_on_holiday(club) {
        if !out.is_null() {
            *out = 0;
        }
        return 0;
    }
    let f: unsafe extern "thiscall" fn(usize, usize, usize, *mut usize) -> u32 = core::mem::transmute(0x4cbd20usize);
    f(cm, player, club, out)
}

// ---- bids and loan requests ----

/// The bid reply's second read of the transfer offers setting: 1 rejects, anything else is the computer's answer.
unsafe extern "C" fn bid_setting(this: usize, index: u32, manager: usize, slot: usize, club: usize) -> u32 {
    let f: unsafe extern "thiscall" fn(usize, u32, usize) -> u32 = core::mem::transmute(0x5fea50usize);
    let value = f(this, index, manager);
    if value & 0xff != 2 || slot < 0x10000 || !club_on_holiday(club) {
        return value;
    }
    let offer = d(slot) as usize;
    if offer < 0x10000 {
        return value;
    }
    let player = d(0xae23bc) as usize + 0x6e * d(offer + 0xc) as usize;
    if SELL_LISTED && !listed(player) {
        return 1;
    }
    let asking = d(player + 0x52) as i32;
    let fee = core::ptr::read_unaligned((offer + 0x1b) as *const i32);
    if BELOW_ASKING && asking > 0 && fee < asking {
        return 1;
    }
    value
}

#[unsafe(naked)]
unsafe extern "C" fn bid_setting_stub() {
    // in place of `call 0x5fea50` at 0x8c825d (thiscall, index, manager, ret 8); esi = offer slot, ebp = club
    core::arch::naked_asm!(
        "mov eax, dword ptr [esp+4]",
        "mov edx, dword ptr [esp+8]",
        "push ebp",
        "push esi",
        "push edx",
        "push eax",
        "push ecx",
        "call {f}",
        "add esp, 20",
        "ret 8",
        f = sym bid_setting,
    );
}

/// The predictor's "is the seller a human?" for a loan: a non-zero answer means "the request is not refused here".
unsafe extern "C" fn loan_seller(club: usize, contract: usize) -> u32 {
    if is_human(club, 0) {
        return 1;
    }
    // contract +0x4e bit 2: on the loan list
    (contract >= 0x10000 && *((contract + 0x4e) as *const u8) & 2 != 0 && club_on_holiday(club)) as u32
}

#[unsafe(naked)]
unsafe extern "C" fn loan_seller_stub() {
    // in place of `call 0x600a50` at 0x84af6d (cdecl, the caller drops the arguments); edi = the player's contract
    core::arch::naked_asm!(
        "mov eax, dword ptr [esp+4]",
        "push edi",
        "push eax",
        "call {f}",
        "add esp, 8",
        "ret",
        f = sym loan_seller,
    );
}

// ---- national squad ----

/// Ends the holiday, putting back the saved team selection as the holiday settings ask.
pub(crate) unsafe fn end_holiday(manager: usize) {
    let humans = d(HUMANS) as usize;
    let set: unsafe extern "thiscall" fn(usize, u32, usize) = core::mem::transmute(0x5fd2f0usize);
    let restore = setting(3, manager) != 0;
    set(humans, 0, manager);
    let team = d(manager + 0x39) as usize;
    if team < 0x10000 || !restore {
        return;
    }
    let saved: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x5fed50usize);
    let clear: unsafe extern "thiscall" fn(usize, usize, u32, u32, u32) = core::mem::transmute(0x896fe0usize);
    let pick: unsafe extern "thiscall" fn(usize, usize, u32, usize, u32) = core::mem::transmute(0x896a90usize);
    let list = saved(humans, manager);
    let tactics = d(0xde1d08) as usize;
    if list < 0x10000 || tactics < 0x10000 {
        return;
    }
    clear(tactics, team, 0, 0, 0);
    for slot in 0..16u32 {
        let id = d(list + 8 * slot as usize) as i32;
        if id < 0 {
            continue;
        }
        let player = d(0xae23bc) as usize + 0x6e * id as usize;
        if d(player + 0x39) as usize == team {
            pick(tactics, team, slot, player, 0);
        }
    }
}

/// NationalTeams::select_squad (thiscall, nation, squad, date, fixture, forced, ret 0x14); squad 0 is the senior one.
unsafe extern "thiscall" fn select_squad(this: usize, nation: usize, squad: u32, date: usize, fixture: usize, forced: u32) -> u32 {
    if squad & 0xff == 0 && nation >= 0x10000 && d(d(HUMANS) as usize + 0xc) != 0 {
        let team_of: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(0x53b3d0usize);
        let team = team_of(nation);
        if team >= 0x10000 {
            let manager = d(team + 0xcf) as usize;
            if manager >= 0x10000 && club_on_holiday(team) {
                end_holiday(manager);
                registro::linha("holiday_stop_national: holiday ended, a national squad is due");
            }
        }
    }
    let f: unsafe extern "thiscall" fn(usize, usize, u32, usize, usize, u32) -> u32 = core::mem::transmute(0x76c120usize);
    f(this, nation, squad, date, fixture, forced)
}

// ---- job applications ----

/// apply_for_job (thiscall, club, applicant, ret 8), as the holiday calls it.
unsafe extern "thiscall" fn apply(this: usize, club: usize, applicant: usize) {
    let (division, nation) = (d(club + 0x57) as usize, d(club + 0x53) as usize);
    let reputation = if division >= 0x10000 { core::ptr::read_unaligned((division + 0x69) as *const i16) } else { 0 };
    let region = if nation >= 0x10000 { *((nation + 0x76) as *const u8) } else { 0 };
    let wanted = match JOB_REGION {
        0 => true,
        255 => matches!(region, 5 | 6 | 11 | 13 | 14),
        r => region == r,
    };
    if reputation < JOB_LEVEL || !wanted {
        return;
    }
    let f: unsafe extern "thiscall" fn(usize, usize, usize) = core::mem::transmute(0x69ca00usize);
    f(this, club, applicant)
}

fn region_code(word: &str) -> u8 {
    match word {
        "british-isles" => 14,
        "central-europe" => 5,
        "southern-europe" => 13,
        "eastern-europe" => 6,
        "scandinavia" => 11,
        "europe" => 255,
        "south-america" => 12,
        "north-america" => 9,
        "central-america" => 4,
        "africa" => 1,
        "north-africa" => 8,
        "middle-east" => 7,
        "asia" => 2,
        "oceania" => 10,
        _ => 0,
    }
}

/// Redirects a group of calls only if every one of them is still the original's.
unsafe fn group(key: &str, calls: &[(usize, usize, usize)]) -> bool {
    if !calls.iter().all(|&(at, from, _)| chamada::vai_para(at, from)) {
        registro::linha(&format!("{key}: this part of the exe differs from 3.9.68; off"));
        return false;
    }
    for &(at, _, to) in calls {
        chamada::trocar(at, to);
    }
    registro::linha(&format!("{key}: on"));
    true
}

pub(crate) unsafe fn instalar() {
    let path = std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).unwrap_or_else(|_| "tweaks.cfg".into());
    let Ok(text) = std::fs::read_to_string(path) else { return };
    for (k, v) in text.lines().filter_map(|l| l.split('#').next()?.split_once('=')) {
        let v = v.trim();
        match k.trim() {
            "holiday_keep_squad" => KEEP_SQUAD = v == "1",
            "holiday_sell_listed_only" => SELL_LISTED = v == "1",
            "holiday_reject_below_asking" => BELOW_ASKING = v == "1",
            "holiday_loan_listed" => LOAN_LISTED = v == "1",
            "holiday_stop_national" => STOP_NATIONAL = v == "1",
            "holiday_job_level" => JOB_LEVEL = v.parse().unwrap_or(0),
            "holiday_job_region" => JOB_REGION = region_code(v),
            _ => {}
        }
    }
    if KEEP_SQUAD {
        let first = to_first as *const () as usize;
        let reserves = to_reserves as *const () as usize;
        let mut calls = vec![(0x4cb02b, 0x4cbd20, toggle as *const () as usize)];
        calls.extend([0x83e770, 0x83e80f].map(|at| (at, 0x4cc0b0, first)));
        calls.extend([0x83d3f4, 0x83dc66, 0x83dcbc, 0x83e456, 0x83e60e, 0x83e84a].map(|at| (at, 0x4cc0f0, reserves)));
        group("holiday_keep_squad", &calls);
    }
    if SELL_LISTED || BELOW_ASKING {
        group("holiday_sell_listed_only / holiday_reject_below_asking", &[(0x8c825d, 0x5fea50, bid_setting_stub as *const () as usize)]);
    }
    if LOAN_LISTED {
        group("holiday_loan_listed", &[(0x84af6d, 0x600a50, loan_seller_stub as *const () as usize)]);
    }
    if STOP_NATIONAL {
        let to = select_squad as *const () as usize;
        let calls = [0x76ab8e, 0x76aba9, 0x76bc23, 0x76bdcf, 0x76be96, 0x76c021, 0x784630, 0x78468a].map(|at| (at, 0x76c120, to));
        group("holiday_stop_national", &calls);
    }
    if JOB_LEVEL > 0 || JOB_REGION != 0 {
        group("holiday_job_level / holiday_job_region", &[(0x69c50b, 0x69ca00, apply as *const () as usize)]);
    }
}
