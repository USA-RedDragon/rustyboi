//! ROM mapper snapshots for clients that need to explore write paths without a bus.

use super::ems::Ems;
use super::mapper::{Banking, Geom, Mapper};
use super::mmm01::{Layout, Mmm01};
use super::unlicensed::{M161, WisdomTree};
use super::{Cartridge, ROM_SIZE_OFFSET};
use std::io;

/// A copyable snapshot of a ROM mapper's registers and geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RomMapping {
    board: Board,
    banks: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Board {
    M161(M161),
    WisdomTree(WisdomTree),
    Mmm01(Mmm01),
    Ems(Ems),
}

impl RomMapping {
    fn new(mapper: &Mapper, banks: usize) -> Option<Self> {
        let board = match mapper {
            Mapper::M161(m) => Board::M161(*m),
            Mapper::WisdomTree(m) => Board::WisdomTree(*m),
            Mapper::Mmm01(m) => Board::Mmm01(*m),
            Mapper::Ems(m) => Board::Ems(*m),
            _ => return None,
        };
        Some(Self { board, banks })
    }

    /// Mapper name for diagnostics.
    pub fn name(self) -> &'static str {
        match self.board {
            Board::M161(_) => "m161",
            Board::WisdomTree(_) => "wisdom-tree",
            Board::Mmm01(_) => "mmm01",
            Board::Ems(_) => "ems",
        }
    }

    /// Physical mask ROM bank count, in 16 KiB units.
    pub fn bank_count(self) -> usize {
        self.banks
    }

    /// Physical mask ROM bank at a CPU address, or `None` outside mask ROM.
    pub fn bank_at(self, addr: u16) -> Option<usize> {
        let geometry = Geom {
            rom_banks: self.banks,
            ram_banks: 0,
        };
        let board: &dyn Banking = match &self.board {
            Board::M161(m) => m,
            Board::WisdomTree(m) => m,
            Board::Mmm01(m) => m,
            Board::Ems(m) => m,
        };
        match addr {
            0x0000..=0x3FFF => Some(board.rom_bank0(geometry)),
            0x4000..=0x7FFF => Some(board.rom_bankn(geometry)),
            _ => None,
        }
    }

    /// Physical file offset of a CPU address under these registers.
    pub fn rom_offset(self, addr: u16) -> Option<usize> {
        self.bank_at(addr)
            .map(|bank| bank * 0x4000 + usize::from(addr & 0x3FFF))
    }

    /// Apply one write. If the data is unknown and can affect the result, return `None`.
    pub fn after_write(mut self, addr: u16, data: Option<u8>) -> Option<Self> {
        match &mut self.board {
            Board::M161(m) if M161::claims_rom_write(addr) => {
                m.write_rom(data)?;
            }
            Board::WisdomTree(m) if WisdomTree::claims_rom_write(addr) => m.write_rom(addr),
            Board::Mmm01(m) if addr < 0x8000 => m.write(addr, data?),
            Board::Ems(m) => {
                m.write(addr, data)?;
            }
            _ => {}
        }
        Some(self)
    }
}

impl Cartridge {
    /// Obtain the initial ROM mapping without allocating ROM, RAM or peripherals.
    /// Returns `None` for boards that do not yet expose branchable snapshots.
    pub fn probe_rom_mapping(data: &[u8]) -> Result<Option<RomMapping>, io::Error> {
        let layout = Layout::detect(data);
        let header = &data[layout.map_or(0, |layout| layout.header_base(data.len()))..];
        let size_code = *header
            .get(ROM_SIZE_OFFSET)
            .filter(|_| data.len() >= 0x150)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ROM too small"))?;
        let kind = header[super::CARTRIDGE_TYPE_OFFSET];
        let banks = Self::compute_rom_banks(size_code, data.len())?;
        if let Some(layout) = layout {
            let mapper = Mapper::Mmm01(Mmm01::new(layout));
            return Ok(RomMapping::new(&mapper, data.len() / 0x4000));
        }
        let unl = Self::detect_unl_mapper(data);
        if !matches!(
            unl,
            super::UnlMapper::M161 | super::UnlMapper::WisdomTree | super::UnlMapper::Ems
        ) {
            return Ok(None);
        }
        let mapper = Mapper::from_header(&unl, kind, false, banks, 0);
        Ok(RomMapping::new(&mapper, banks))
    }

    /// Obtain the currently active mapper registers, when snapshots are supported.
    pub fn rom_mapping(&self) -> Option<RomMapping> {
        RomMapping::new(&self.mapper, self.rom_banks)
    }
}
