//! MMM01 multicart register file and physical bank wiring.

use super::header::{CARTRIDGE_TYPE_OFFSET, find_logo_in_boot_rom};
use super::mapper::{Banking, Geom};
use serde::{Deserialize, Serialize};

pub(super) const MMM01: u8 = 0x0B;
pub(super) const MMM01_RAM_BATTERY: u8 = 0x0D;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) enum Layout {
    #[default]
    MenuLast,
    MenuFirst,
}

impl Layout {
    pub(super) fn detect(data: &[u8]) -> Option<Self> {
        let tail = data.len().checked_sub(0x8000)?;
        if !data.len().is_power_of_two() {
            return None;
        }
        if valid_menu(&data[tail..]) {
            Some(Self::MenuLast)
        } else if valid_menu(data) {
            Some(Self::MenuFirst)
        } else {
            None
        }
    }

    pub(super) fn header_base(self, len: usize) -> usize {
        match self {
            Self::MenuLast => len - 0x8000,
            Self::MenuFirst => 0,
        }
    }

    fn input_bank(self, bank: usize, bank_count: usize) -> usize {
        match self {
            Self::MenuLast => bank % bank_count,
            Self::MenuFirst => (bank + 2) % bank_count,
        }
    }
}

fn valid_menu(menu: &[u8]) -> bool {
    let checksum = menu[0x134..0x14D]
        .iter()
        .fold(0u8, |sum, &byte| sum.wrapping_sub(byte).wrapping_sub(1));
    matches!(menu[CARTRIDGE_TYPE_OFFSET], MMM01..=MMM01_RAM_BATTERY)
        && checksum == menu[0x14D]
        && find_logo_in_boot_rom(&menu[0x104..0x134]) == Some(0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) struct Mmm01 {
    pub(super) layout: Layout,
    mapped: bool,
    pub(super) ram_enabled: bool,
    rom_low: u8,
    rom_mid: u8,
    rom_high: u8,
    rom_mask: u8,
    ram_low: u8,
    ram_high: u8,
    ram_mask: u8,
    mode: bool,
    mode_locked: bool,
    multiplex: bool,
}

impl Mmm01 {
    pub(super) fn new(layout: Layout) -> Self {
        Self {
            layout,
            ..Self::default()
        }
    }

    pub(super) fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x0000..=0x1FFF => {
                self.ram_enabled = value & 0x0F == 0x0A;
                if !self.mapped {
                    self.ram_mask = (value >> 4) & 3;
                    self.mapped = value & 0x40 != 0;
                }
            }
            0x2000..=0x3FFF => {
                self.rom_low = (self.rom_low & self.rom_mask) | (value & 0x1F & !self.rom_mask);
                if !self.mapped {
                    self.rom_mid = (value >> 5) & 3;
                }
            }
            0x4000..=0x5FFF => {
                self.ram_low = (self.ram_low & self.ram_mask) | (value & 3 & !self.ram_mask);
                if !self.mapped {
                    self.ram_high = (value >> 2) & 3;
                    self.rom_high = (value >> 4) & 3;
                    self.mode_locked = value & 0x40 != 0;
                }
            }
            0x6000..=0x7FFF => {
                if !self.mode_locked {
                    self.mode = value & 1 != 0;
                }
                if !self.mapped {
                    self.rom_mask = (value >> 1) & 0x1E;
                    self.multiplex = value & 0x40 != 0;
                }
            }
            _ => {}
        }
    }

    fn rom_bank(&self, geometry: Geom, upper: bool) -> usize {
        if !self.mapped {
            return self.layout.input_bank(
                geometry.rom_banks - if upper { 1 } else { 2 },
                geometry.rom_banks,
            );
        }
        let lo = if upper {
            self.rom_low | u8::from(self.rom_low & !self.rom_mask == 0)
        } else {
            self.rom_low & self.rom_mask
        };
        let mid = if !self.multiplex {
            self.rom_mid
        } else if upper || self.mode {
            self.ram_low
        } else {
            self.ram_low & self.ram_mask
        };
        let bank = (usize::from(self.rom_high) << 7) | (usize::from(mid) << 5) | usize::from(lo);
        self.layout.input_bank(bank, geometry.rom_banks)
    }
}

impl Banking for Mmm01 {
    fn rom_bank0(&self, geometry: Geom) -> usize {
        self.rom_bank(geometry, false)
    }

    fn rom_bankn(&self, geometry: Geom) -> usize {
        self.rom_bank(geometry, true)
    }

    fn ram_bank(&self, geometry: Geom) -> usize {
        let lo = if self.multiplex {
            self.rom_mid
        } else if self.mode {
            self.ram_low
        } else {
            self.ram_low & self.ram_mask
        };
        usize::from((self.ram_high << 2) | lo) % geometry.ram_banks.max(1)
    }
}
