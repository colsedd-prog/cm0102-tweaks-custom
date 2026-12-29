//! `staff_contract_view`: the staff search gets the Contract view the player search already has (club, basic wage,
//! contract expiry, releases), with the same click-to-sort headers. Staff have no transfer value, so the last column
//! keeps their reputation, headed "Rep." and sorted by it.

use super::*;

const MENU_SKIP: usize = 0x80a25a; // je 0x80a470: the View menu skips Contract, Stats and More Stats for staff
const MENU_SKIP_BYTES: [u8; 6] = [0x0f, 0x84, 0x10, 0x02, 0x00, 0x00];
const VALUE_HEADER: usize = 0x80bee9; // the Contract view's "Value" header: call 0x8040a0
const CELL_BUTTON: usize = 0x8040a0;

static mut WATCH: escolha::Watch = escolha::Watch::new();
static mut ON: bool = false;

unsafe fn read() {
    let Some(pairs) = (*core::ptr::addr_of_mut!(WATCH)).changed() else { return };
    ON = pairs.iter().any(|(k, v)| k == "staff_contract_view" && v == "on");
}

/// Adds "Contract" to the View menu of a staff search.
unsafe extern "C" fn menu(popup: usize) {
    read();
    if !ON {
        return;
    }
    let translate: unsafe extern "C" fn(usize, usize) -> usize = core::mem::transmute(0x66f4e0usize);
    translate(0xde1f64, 0xa7e710); // "  Contract"
    let chosen = d(d(0xdd6cc8) as usize) & 0x40 != 0;
    #[allow(clippy::type_complexity)]
    let item: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize, usize) -> usize =
        core::mem::transmute(0x55f990usize);
    let display = d(0xb74c4c + 0x300 * w(0xb77c7a) as usize);
    item(display as usize, if chosen { 0x2002 } else { 2 }, 0, 0, 0, 0, 0, 0, 0x10, w(0xae31aa) as u16 as usize,
        w(0xaebdec) as u16 as usize, 1, 1, w(0xaebdea) as u16 as usize, 0xde1f64, 0, 0x12, 0x40, popup);
}

#[unsafe(naked)]
unsafe extern "C" fn menu_stub() {
    // esi = the popup; then on to where the skipped branch went
    core::arch::naked_asm!("pushad", "push esi", "call {m}", "add esp, 4", "popad", "push 0x80a470", "ret", m = sym menu);
}

#[allow(clippy::type_complexity)]
unsafe extern "thiscall" fn value_header(this: usize, area: usize, col: usize, row: usize, style: usize, colour: usize, flags: usize, font: usize, text_colour: usize, text: *const u8, id: usize, data: usize) -> usize {
    let original: unsafe extern "thiscall" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, *const u8, usize, usize) -> usize =
        core::mem::transmute(CELL_BUTTON);
    let parameter: unsafe extern "thiscall" fn(usize, usize) -> usize = core::mem::transmute(0x7ff010usize);
    let session = parameter(0xb74450, 0);
    // the current list's type: 3 = staff search
    if session >= 0x10000 && b(session + 688 * b(session) as usize + 0xb) == 3 {
        return original(this, area, col, row, style, colour, flags, font, text_colour, b"Rep.\0".as_ptr(), id, 0x200);
    }
    original(this, area, col, row, style, colour, flags, font, text_colour, text, id, data)
}

pub(crate) unsafe fn instalar() {
    if core::slice::from_raw_parts(MENU_SKIP as *const u8, 6) != MENU_SKIP_BYTES || !chamada::vai_para(VALUE_HEADER, CELL_BUTTON) {
        return registro::linha("staff_contract_view: the search screen differs from 3.9.68; off");
    }
    let to = (menu_stub as *const () as usize).wrapping_sub(MENU_SKIP + 6) as u32;
    let mut old = 0u32;
    crate::VirtualProtect((MENU_SKIP + 2) as *mut c_void, 4, 0x40, &mut old);
    core::ptr::write_unaligned((MENU_SKIP + 2) as *mut u32, to);
    crate::VirtualProtect((MENU_SKIP + 2) as *mut c_void, 4, old, &mut old);
    crate::FlushInstructionCache(crate::GetCurrentProcess(), MENU_SKIP as *const c_void, 6);
    chamada::trocar(VALUE_HEADER, value_header as *const () as usize);
    read();
}
