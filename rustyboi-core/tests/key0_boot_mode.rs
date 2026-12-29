#![cfg(feature = "authored-boot-fixture")]

use rustyboi_core_lib::{
    cartridge::Cartridge,
    gb::{GB, Hardware},
};

fn bank_zero_after_two_writes(gb: &mut GB) -> u8 {
    gb.write_memory(0xFF4F, 0);
    gb.write_memory(0x8000, 0x5B);
    gb.write_memory(0xFF4F, 1);
    gb.write_memory(0x8000, 0xA6);
    gb.write_memory(0xFF4F, 0);
    gb.read_memory(0x8000)
}

#[test]
fn boot_handoff_locks_key0_selection_until_reset() {
    let mut rom = [0; 0x8000];
    rom[0x0143] = 0x80;
    rom[0x0040] = 0xC7;
    let mut page = [0; 256];
    page[0x40] = 0x39;
    let mut gb = GB::new(Hardware::CGBE);
    gb.insert(Cartridge::from_bytes(&rom).unwrap());
    gb.install_authored_boot_fixture(&page);

    for (mode, after_lock) in [
        (Some(0x04), 0xA6),
        (None, 0x5B),
        (Some(0x01), 0x5B),
        (Some(0x80), 0x5B),
        (Some(0x04), 0xA6),
    ] {
        assert_eq!(gb.read_memory(0xFF50), 0);
        assert_eq!(gb.read_memory(0x0040), 0x39);
        if let Some(mode) = mode {
            gb.write_memory(0xFF4C, mode);
        }
        gb.write_memory(0xFF50, 0);
        assert_eq!(gb.read_memory(0x0040), 0x39);
        assert_eq!(bank_zero_after_two_writes(&mut gb), 0x5B);
        gb.write_memory(0xFF4F, 1);
        assert_eq!(gb.read_memory(0xFF4F), 0xFF);
        gb.write_memory(0xFF50, 0x11);
        assert_eq!(gb.read_memory(0xFF50), 0xFF);
        assert_eq!(
            gb.read_memory(0xFF4F),
            if after_lock == 0xA6 { 0xFE } else { 0xFF }
        );
        assert_eq!(gb.read_memory(0x0040), 0xC7);
        gb.write_memory(0xFF50, 0);
        assert_eq!(gb.read_memory(0x0040), 0xC7);
        assert_eq!(bank_zero_after_two_writes(&mut gb), after_lock);
        gb.write_memory(0xFF4C, mode.unwrap_or(0) ^ 0x04);
        gb.insert(Cartridge::from_bytes(&rom).unwrap());
        #[cfg(feature = "interpreter")]
        {
            gb.cpu_registers_mut().pc = 0x0100;
            assert_eq!(gb.run_boot_rom(), 0);
            assert_eq!(gb.get_cpu_registers().pc, 0x0100);
        }
        assert_eq!(bank_zero_after_two_writes(&mut gb), after_lock);
        gb.reset();
    }
}

#[test]
fn explicitly_skipped_boot_keeps_header_mode_after_insertion() {
    let dmg = [0; 0x8000];
    let mut cgb = dmg;
    cgb[0x0143] = 0x80;
    for pending in [false, true] {
        let mut gb = GB::new(Hardware::CGBE);
        gb.insert(Cartridge::from_bytes(&cgb).unwrap());
        gb.install_authored_boot_fixture(&[0; 256]);
        if pending {
            gb.write_memory(0xFF4C, 0x04);
        }
        gb.skip_bios();
        assert_eq!(gb.read_memory(0xFF50), 0xFF);
        assert_eq!(bank_zero_after_two_writes(&mut gb), 0x5B);
        gb.insert(Cartridge::from_bytes(&dmg).unwrap());
        assert_eq!(bank_zero_after_two_writes(&mut gb), 0xA6);
        gb.insert(Cartridge::from_bytes(&cgb).unwrap());
        assert_eq!(bank_zero_after_two_writes(&mut gb), 0x5B);
    }
}
