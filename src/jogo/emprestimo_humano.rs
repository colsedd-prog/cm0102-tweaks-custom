//! `loan_human_window`, `loan_human_limits`, `loan_human_on_loan`: lift, for a human manager's club only, what still
//! blocks a loan request in `can_loan_player` (0x8d0040). AI clubs are never affected.
//!
//! - window: the borrowing nation's rule (virtual +0x20) and the owner's end-loan rule test the transfer window through
//!   `find_open_window` (0x8e8e50) or `window_contains_date` (0x8e8c40, Italy): both answer "open" while a human club's
//!   rule is being asked.
//! - limits: the rule's refusals 0x1d (same division), 0x1e (five a season), 0x26 (two at once), 0x25 (Italy, four) and
//!   0x1f (Spain, same division) are turned into "yes". England tests the window after its limits, so it is tested here.
//! - already on loan: the request screen no longer sees the old loan; when the new loan is signed, the old one is ended
//!   first (`end_loan`, 0x4d07e0), so the player goes back to his owner and leaves from there.
//!
//! The rule is asked twice: on the request (screen) and when the player accepts (0x8c2489); both go through the
//! nations' rule tables, patched below.

use super::*;

const SCREEN_CALL: usize = 0x8f96c2; // call can_loan_player, from the human's loan screen
const ON_LOAN_CALL: usize = 0x8d00de; // call get_loan_contract, inside can_loan_player

/// The 29 rule tables (28 nations and the base); +0x20 is can_loan_player.
const TABLES: [usize; 29] = [
    0x9674a0, 0x967830, 0x967c10, 0x968838, 0x969394, 0x969860, 0x969f4c, 0x96a188, 0x96a75c, 0x96ae48, 0x96b3cc,
    0x96b784, 0x96ba88, 0x96c190, 0x96c96c, 0x96ccfc, 0x96cfec, 0x96df9c, 0x96dfe4, 0x96e61c, 0x96e9c0, 0x96f340,
    0x96f838, 0x96fdec, 0x970368, 0x970458, 0x97075c, 0x970a38, 0x970a9c,
];
/// The rules that can refuse: England, Scotland, Ireland, Italy, Spain, Australia, Norway, Turkey, Finland.
const REFUSERS: [usize; 9] = [0x579d60, 0x7f6650, 0x63c3d0, 0x661770, 0x859630, 0x412dd0, 0x794760, 0x902240, 0x5a9af0];
const ENGLAND: usize = 0x579d60;

static mut WINDOW: bool = false;
static mut LIMITS: bool = false;
static mut ON_LOAN: bool = false;
static mut ORIGINALS: [usize; 29] = [0; 29];
static mut FORCE_OPEN: bool = false;
static mut SKIP_LOAN_OF: usize = 0;
static mut T_FIND: usize = 0;
static mut T_CONTAINS: usize = 0;
static mut T_SIGN: usize = 0;

unsafe fn human(club: usize) -> bool {
    let f: unsafe extern "C" fn(usize, u32, u32, usize, u32) -> u32 = core::mem::transmute(0x600a50usize);
    club >= 0x10000 && f(club, 0, 1, 0, 0) != 0
}

unsafe fn loan_contract(cm: usize, person: usize) -> usize {
    let f: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x4cf6d0usize);
    f(cm, person)
}

unsafe extern "thiscall" fn find_open_window(rule: usize, date: usize, out: *mut usize) -> u32 {
    if FORCE_OPEN {
        if !out.is_null() {
            *out = 0;
        }
        return 1;
    }
    let f: unsafe extern "thiscall" fn(usize, usize, *mut usize) -> u32 = core::mem::transmute(T_FIND);
    f(rule, date, out)
}

unsafe extern "thiscall" fn window_contains(rule: usize, date: usize, window: usize) -> u32 {
    if FORCE_OPEN {
        return 1;
    }
    let f: unsafe extern "thiscall" fn(usize, usize, usize) -> u32 = core::mem::transmute(T_CONTAINS);
    f(rule, date, window)
}

/// The nations' can_loan_player (thiscall, club, player, message, &reason, ret 0x10).
unsafe extern "thiscall" fn rule_can_loan(rule: usize, club: usize, player: usize, message: usize, reason: *mut u16) -> u32 {
    let table = d(rule);
    let Some(i) = TABLES.iter().position(|&t| t == table) else { return 1 };
    let address = ORIGINALS[i];
    let original: unsafe extern "thiscall" fn(usize, usize, usize, usize, *mut u16) -> u32 = core::mem::transmute(address);
    if !(WINDOW || LIMITS) || !human(club) {
        return original(rule, club, player, message, reason);
    }
    let before = FORCE_OPEN;
    FORCE_OPEN = before || WINDOW;
    let mut code = 0u16;
    let mut result = original(rule, club, player, message, &mut code);
    FORCE_OPEN = before;
    if result == 0 && LIMITS && matches!(code, 0x1d | 0x1e | 0x1f | 0x25 | 0x26) {
        if address == ENGLAND && !(WINDOW || before) && find_open_window(rule, 0xae2c90, core::ptr::null_mut()) == 0 {
            code = 9;
        } else {
            result = 1;
        }
    }
    if result == 0 && !reason.is_null() {
        *reason = code;
    }
    result
}

/// The loan screen's call to can_loan_player (thiscall, club, player, message, ret 0xc).
unsafe extern "thiscall" fn screen(tm: usize, club: usize, player: usize, message: usize) -> u32 {
    let mine = human(club) && player >= 0x10000;
    if mine {
        FORCE_OPEN = WINDOW;
        if ON_LOAN {
            let cm = d(0xae1050);
            let loan = loan_contract(cm, player);
            let owner: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x4cf5a0usize);
            let main = owner(cm, player);
            // not a player already borrowed by this club, and not one this club owns
            if loan != 0 && main != 0 && d(loan + 4) != d(club) && d(main + 4) != d(club) {
                SKIP_LOAN_OF = player;
            }
        }
    }
    let original: unsafe extern "thiscall" fn(usize, usize, usize, usize) -> u32 = core::mem::transmute(0x8d0040usize);
    let result = original(tm, club, player, message);
    FORCE_OPEN = false;
    SKIP_LOAN_OF = 0;
    result
}

unsafe extern "thiscall" fn on_loan(cm: usize, player: usize) -> usize {
    if player != 0 && player == SKIP_LOAN_OF {
        return 0;
    }
    loan_contract(cm, player)
}

/// sign_loan_contract (0x4d01e0, thiscall, ret 4): a human club taking a player who is already on loan ends that loan.
unsafe extern "thiscall" fn sign(cm: usize, contract: usize) {
    if contract != 0 {
        let (staff, club) = (d(contract), d(contract + 4));
        if staff < d(0xae2364) && club < d(0xae235c) {
            let person = d(0xae23bc) + 0x6e * staff as usize;
            if human(d(0xae23b4) + 0x245 * club as usize) && d(person + 0x39) != 0 {
                let old = loan_contract(cm, person);
                if old != 0 && d(old + 4) != club {
                    let end: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(0x4d07e0usize);
                    end(cm, person);
                }
            }
        }
    }
    let original: unsafe extern "thiscall" fn(usize, usize) = core::mem::transmute(T_SIGN);
    original(cm, contract)
}

unsafe fn write(at: usize, bytes: &[u8]) {
    let mut old = 0u32;
    crate::VirtualProtect(at as *mut c_void, bytes.len(), 0x40, &mut old);
    core::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
    crate::VirtualProtect(at as *mut c_void, bytes.len(), old, &mut old);
    crate::FlushInstructionCache(crate::GetCurrentProcess(), at as *const c_void, bytes.len());
}

/// The call at `at` still goes to `to` (3.9.68).
unsafe fn calls(at: usize, to: usize) -> bool {
    *(at as *const u8) == 0xe8 && (at + 5).wrapping_add(core::ptr::read_unaligned((at + 1) as *const i32) as usize) == to
}

unsafe fn redirect(at: usize, to: usize) {
    write(at + 1, &(to.wrapping_sub(at + 5) as u32).to_le_bytes());
}

unsafe fn starts(at: usize, bytes: &[u8]) -> bool {
    core::slice::from_raw_parts(at as *const u8, bytes.len()) == bytes
}

pub(crate) unsafe fn instalar() {
    let path = std::env::current_exe().map(|p| p.with_file_name("tweaks.cfg")).unwrap_or_else(|_| "tweaks.cfg".into());
    let Ok(text) = std::fs::read_to_string(path) else { return };
    for (k, v) in text.lines().filter_map(|l| l.split('#').next()?.split_once('=')) {
        let on = v.trim() == "1";
        match k.trim() {
            "loan_human_window" => WINDOW = on,
            "loan_human_limits" => LIMITS = on,
            "loan_human_on_loan" => ON_LOAN = on,
            _ => {}
        }
    }
    if !(WINDOW || LIMITS || ON_LOAN) {
        return;
    }
    const FIND: [u8; 6] = [0x53, 0x56, 0x8b, 0xf1, 0x32, 0xdb];
    const CONTAINS: [u8; 6] = [0x64, 0xa1, 0x00, 0x00, 0x00, 0x00];
    const SIGN: [u8; 7] = [0x6a, 0xff, 0x68, 0x1b, 0x6e, 0x95, 0x00];
    let tables_ok = TABLES.iter().all(|&t| {
        let f = d(t + 0x20);
        f == 0x40a600 || f == 0x5ed060 || f == 0x793900 || REFUSERS.contains(&f)
    });
    if !(tables_ok && calls(SCREEN_CALL, 0x8d0040) && calls(ON_LOAN_CALL, 0x4cf6d0) && starts(0x8e8e50, &FIND)
        && starts(0x8e8c40, &CONTAINS) && starts(0x4d01e0, &SIGN))
    {
        return registro::linha("loan_human_*: the loan code differs from 3.9.68; all three off");
    }
    if WINDOW || LIMITS {
        let (Some(find), Some(contains)) = (
            crate::origem::trampolim(0x8e8e50, &FIND, find_open_window as *const () as usize),
            crate::origem::trampolim(0x8e8c40, &CONTAINS, window_contains as *const () as usize),
        ) else {
            return registro::linha("loan_human_*: could not allocate the code stubs; all three off");
        };
        (T_FIND, T_CONTAINS) = (find, contains);
        for (i, &t) in TABLES.iter().enumerate() {
            ORIGINALS[i] = d(t + 0x20);
            write(t + 0x20, &(rule_can_loan as *const () as usize as u32).to_le_bytes());
        }
    }
    if ON_LOAN {
        match crate::origem::trampolim(0x4d01e0, &SIGN, sign as *const () as usize) {
            Some(t) => {
                T_SIGN = t;
                redirect(ON_LOAN_CALL, on_loan as *const () as usize);
            }
            None => {
                ON_LOAN = false;
                registro::linha("loan_human_on_loan: could not allocate the code stub; off");
            }
        }
    }
    redirect(SCREEN_CALL, screen as *const () as usize);
    registro::linha(&format!("loan_human_*: window {}, limits {}, on loan {}", { WINDOW }, { LIMITS }, { ON_LOAN }));
}
