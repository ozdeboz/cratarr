//! The moving file: it names c, and calls a method of d's type that c's function returns.
pub fn t() -> u32 {
    fix_c::make().n()
}
