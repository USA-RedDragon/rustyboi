//! EMS multicart extension of the MBC5 registers.

use super::mapper::{Banking, Geom};
use super::mbc5::Mbc5State;
use serde::{Deserialize, Serialize};

pub(super) fn detected(data: &[u8]) -> bool {
    let Some(title) = data.get(0x134..0x143) else {
        return false;
    };
    let padded = |name: &[u8]| {
        title
            .strip_prefix(name)
            .is_some_and(|tail| tail.iter().all(|&byte| byte == 0))
    };
    (data.get(0x147) == Some(&0x1B) && data.get(0x14A) == Some(&0xE1))
        || (data.len() > 0x8000 && (padded(b"EMSMENU") || padded(b"GB16M")))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) struct Ems {
    pub(super) ram_enabled: bool,
    configure: bool,
    bank_or: u8,
    regs: Mbc5State,
}

impl Ems {
    pub(super) fn write(&mut self, addr: u16, value: Option<u8>) -> Option<()> {
        match addr {
            0x1000 => match value? {
                0xA5 => self.configure = true,
                0x98 => self.configure = false,
                _ => {}
            },
            0x0000..=0x1FFF => self.ram_enabled = value? & 0x0F == 0x0A,
            0x2000..=0x3FFF => self.regs.write_rom(addr, value?),
            0x4000..=0x5FFF => self.regs.ram_bank = value?,
            0x7000 if self.configure => self.bank_or = self.regs.rom_bank_low,
            _ => {}
        }
        Some(())
    }
}

impl Banking for Ems {
    fn rom_bankn(&self, g: Geom) -> usize {
        (self.regs.rom_bank() | usize::from(self.bank_or)) % g.rom_banks
    }

    fn rom_bank0(&self, g: Geom) -> usize {
        usize::from(self.bank_or) % g.rom_banks
    }

    fn ram_bank(&self, g: Geom) -> usize {
        self.regs.ram_bank(g)
    }
}
