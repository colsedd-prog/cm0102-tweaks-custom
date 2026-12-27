//! Redirecting one `call` of the exe to our code, after checking it still goes where 3.9.68 sends it.

use super::*;

/// The call at `at` still goes to `to`.
pub(crate) unsafe fn vai_para(at: usize, to: usize) -> bool {
    *(at as *const u8) == 0xe8 && (at + 5).wrapping_add(core::ptr::read_unaligned((at + 1) as *const i32) as usize) == to
}

pub(crate) unsafe fn trocar(at: usize, to: usize) {
    let target = (to.wrapping_sub(at + 5) as u32).to_le_bytes();
    let mut old = 0u32;
    crate::VirtualProtect((at + 1) as *mut c_void, 4, 0x40, &mut old);
    core::ptr::copy_nonoverlapping(target.as_ptr(), (at + 1) as *mut u8, 4);
    crate::VirtualProtect((at + 1) as *mut c_void, 4, old, &mut old);
    crate::FlushInstructionCache(crate::GetCurrentProcess(), at as *const c_void, 5);
}
