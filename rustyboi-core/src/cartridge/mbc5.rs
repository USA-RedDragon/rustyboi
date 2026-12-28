//! MBC5 board: register state + address->bank math.

use super::mapper::{Banking, Geom};
use serde::{Deserialize, Serialize};

// --- board struct + banking ---------------------------------------------

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Mbc5 {
    pub ram_enabled: bool,
    pub regs: Mbc5State,
    pub has_ram: bool,
    pub rumble: bool,
    #[serde(skip, default)]
    pub rumble_motor: bool,
}

impl Banking for Mbc5 {
    fn rom_bankn(&self, g: Geom) -> usize {
        self.regs.rom_bank() % g.rom_banks
    }
    fn rom_bank0(&self, _g: Geom) -> usize {
        0
    }
    fn ram_bank(&self, g: Geom) -> usize {
        self.regs.ram_bank(g)
    }
}


// --- state ---------------------------------------------------------------

/// MBC5 bank registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) struct Mbc5State {
    pub(super) rom_bank_low: u8,  // Lower 8 bits of ROM bank (0x2000-0x2FFF)
    pub(super) rom_bank_high: u8, // Upper 1 bit of ROM bank (0x3000-0x3FFF) - only bit 0 used
    pub(super) ram_bank: u8,      // RAM bank select (0x4000-0x5FFF) - 4 bits used (0x00-0x0F)
}

impl Mbc5State {
    pub(super) fn rom_bank(&self) -> usize {
        usize::from(self.rom_bank_low) | (usize::from(self.rom_bank_high & 1) << 8)
    }

    pub(super) fn ram_bank(&self, g: Geom) -> usize {
        usize::from(self.ram_bank & 0x0F) % g.ram_banks.max(1)
    }

    pub(super) fn write_rom(&mut self, addr: u16, value: u8) {
        if addr < 0x3000 {
            self.rom_bank_low = value;
        } else {
            self.rom_bank_high = value & 1;
        }
    }
}

impl Default for Mbc5State {
    fn default() -> Self {
        Self { rom_bank_low: 1, rom_bank_high: 0, ram_bank: 0 }
    }
}

