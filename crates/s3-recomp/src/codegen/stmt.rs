//! The statements of a block, and the memory they work on.

pub(super) enum Stmt {
    Code(Vec<String>),
    Jump(u32),
    CondJump { condition: String, target: u32 },
    Return,
    /// A return that takes the arguments of the call off the stack.
    ReturnArgs(u32),
    Call { target: u32, next: u32 },
    /// A call to an address that is only known at run time.
    IndirectCall { target: String, next: u32 },
    /// A jump to an address that is only known at run time.
    IndirectJump { target: String },
    ImportCall { dll: String, name: String },
    ImportJump { dll: String, name: String },
}

/// The register a name stands for, its width in bytes and whether it is the
/// high half of a register.
pub(super) fn parse_reg(name: &str) -> Option<(String, u8, bool)> {
    const NAMES: &[(&str, &str)] = &[
        ("eax", "Reg::Eax"),
        ("ecx", "Reg::Ecx"),
        ("edx", "Reg::Edx"),
        ("ebx", "Reg::Ebx"),
        ("esp", "Reg::Esp"),
        ("ebp", "Reg::Ebp"),
        ("esi", "Reg::Esi"),
        ("edi", "Reg::Edi"),
    ];
    let lower = name.to_ascii_lowercase();
    for (full, rust) in NAMES {
        if lower == *full {
            return Some((rust.to_string(), 4, false));
        }
    }
    for (full, rust) in NAMES {
        let short = &full[1..];
        if lower == short {
            return Some((rust.to_string(), 2, false));
        }
        let byte = &short[..1];
        if lower == format!("{byte}l") {
            return Some((rust.to_string(), 1, false));
        }
        if lower == format!("{byte}h") {
            return Some((rust.to_string(), 1, true));
        }
    }
    None
}

pub(super) fn condition(mnemonic: &str) -> Option<&'static str> {
    Some(match mnemonic {
        "je" | "jz" | "sete" | "setz" => "cpu.flags.zf",
        "jne" | "jnz" | "setne" | "setnz" => "!cpu.flags.zf",
        "jl" | "jnge" | "setl" | "setnge" => "cpu.flags.sf != cpu.flags.of",
        "jle" | "jng" | "setle" | "setng" => "cpu.flags.zf || cpu.flags.sf != cpu.flags.of",
        "jg" | "jnle" | "setg" | "setnle" => "!cpu.flags.zf && cpu.flags.sf == cpu.flags.of",
        "jge" | "jnl" | "setge" | "setnl" => "cpu.flags.sf == cpu.flags.of",
        "js" | "sets" => "cpu.flags.sf",
        "jns" | "setns" => "!cpu.flags.sf",
        "ja" | "jnbe" | "seta" | "setnbe" => "!cpu.flags.cf && !cpu.flags.zf",
        "jae" | "jnb" | "jnc" | "setae" | "setnb" | "setnc" => "!cpu.flags.cf",
        "jb" | "jnae" | "jc" | "setb" | "setnae" | "setc" => "cpu.flags.cf",
        "jbe" | "jna" | "setbe" | "setna" => "cpu.flags.cf || cpu.flags.zf",
        "jpe" | "jp" | "setpe" | "setp" => "cpu.flags.pf",
        "jpo" | "jnp" | "setpo" | "setnp" => "!cpu.flags.pf",
        "jo" | "seto" => "cpu.flags.of",
        _ => return None,
    })
}

/// A memory operand, ready to be turned into a call.
pub(super) struct MemRef {
    pub(super) base: Option<String>,
    pub(super) index: Option<String>,
    pub(super) scale: i32,
    pub(super) disp: i64,
    pub(super) thread: bool,
}

impl MemRef {
    pub(super) fn load(&self, size: u8) -> String {
        if self.thread {
            format!(
                "cpu.load_at(cpu.tib(), {}, {}, {}i64, {size})",
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        } else {
            format!(
                "cpu.load({}, {}, {}, {}i64, {size})",
                self.base_arg(),
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        }
    }

    pub(super) fn store(&self, size: u8, value: &str) -> String {
        if self.thread {
            format!(
                "cpu.store_at(cpu.tib(), {}, {}, {}i64, {size}, {value});",
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        } else {
            format!(
                "cpu.store({}, {}, {}, {}i64, {size}, {value});",
                self.base_arg(),
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        }
    }

    pub(super) fn address(&self) -> String {
        if self.thread {
            format!(
                "cpu.addr_at(cpu.tib(), {}, {}, {}i64)",
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        } else {
            format!(
                "cpu.addr({}, {}, {}, {}i64)",
                self.base_arg(),
                self.index_arg(),
                self.scale.max(1),
                self.disp
            )
        }
    }

    fn base_arg(&self) -> String {
        match &self.base {
            Some(reg) => format!("Some({reg})"),
            None => "None".to_string(),
        }
    }

    fn index_arg(&self) -> String {
        match &self.index {
            Some(reg) => format!("Some({reg})"),
            None => "None".to_string(),
        }
    }
}

/// The two values a multiply works on.
///
/// `imul r, r/m` multiplies the value the register had by the source.
/// `imul r, r/m, imm` multiplies the source by the number, and the value
/// the register had is lost.
pub(super) fn imul_operands(current: &str, source: &str, immediate: Option<u32>) -> (String, String) {
    match immediate {
        Some(number) => (source.to_string(), format!("{number}u32")),
        None => (current.to_string(), source.to_string()),
    }
}

/// The accumulator, the value the store and the compare of the processor
/// work with.
pub(super) fn accumulator(size: u8) -> String {
    match size {
        1 => "cpu.r8(Reg::Eax) as u32".to_string(),
        2 => "cpu.r16(Reg::Eax) as u32".to_string(),
        _ => "cpu.r(Reg::Eax)".to_string(),
    }
}

/// Where an instruction writes to.
pub(super) enum Dest {
    Reg(String, u8, bool),
    Mem(MemRef, u8),
}
