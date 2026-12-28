use rustyboi_core_lib::cartridge::Cartridge;
use rustyboi_core_lib::cpu::bus::ExtBusState;
use rustyboi_core_lib::gb::{GB, Hardware};

fn board(rom: &[u8]) -> GB {
    let mut gb = GB::new(Hardware::DMG);
    gb.insert(Cartridge::from_bytes(rom).unwrap());
    gb.skip_bios();
    gb
}

#[test]
fn m161_mapping_snapshot_matches_the_device_latch() {
    let mut rom = vec![0xff; 0x40000];
    rom[0x134..0x13e]
        .copy_from_slice(&[0x54, 0x45, 0x54, 0x52, 0x49, 0x53, 0x20, 0x53, 0x45, 0x54]);
    rom[0x143..0x14a].copy_from_slice(&[0, 0, 0, 0, 0x10, 3, 0]);
    rom[0x19000] = 6;
    rom[0x1d000] = 7;
    let mut gb = board(&rom);
    let mut bus = ExtBusState::default();
    let initial = Cartridge::probe_rom_mapping(&rom).unwrap().unwrap();
    assert_eq!(initial.name(), "m161");
    assert_eq!(initial.bank_count(), 16);
    assert_eq!(initial.bank_at(0x1000), Some(0));
    assert_eq!(initial.bank_at(0x5000), Some(1));
    assert_eq!(initial.bank_at(0x8000), None);
    assert_eq!(gb.cartridge().unwrap().rom_mapping(), Some(initial));
    assert_eq!(initial.after_write(0x2000, None), None);

    gb.ext_write(&mut bus, 0x2000, 0xfb);
    let latched = initial.after_write(0x2000, Some(0xfb)).unwrap();
    assert_eq!(gb.cartridge().unwrap().rom_mapping(), Some(latched));
    assert_eq!(latched.rom_offset(0x1000), Some(0x19000));
    assert_eq!(latched.rom_offset(0x5000), Some(0x1d000));
    assert_eq!(gb.ext_read(&mut bus, 0x1000), 6);
    assert_eq!(gb.ext_read(&mut bus, 0x5000), 7);
    gb.ext_write(&mut bus, 0x6000, 1);
    assert_eq!(gb.cartridge().unwrap().rom_mapping(), Some(latched));
    assert_eq!(latched.after_write(0x6000, None), Some(latched));
    let locked_zero = initial.after_write(0, Some(0)).unwrap();
    assert_eq!(locked_zero.after_write(0, Some(7)), Some(locked_zero));
}

#[test]
fn wisdom_tree_mapping_snapshot_matches_address_selected_pairs() {
    let mut rom = vec![0xff; 0x20000];
    rom[0x143..0x14b].copy_from_slice(&[0, 0, 0, 0, 0xc0, 2, 0, 0xd1]);
    for bank in 0..8 {
        rom[bank * 0x4000 + 0x1000] = bank as u8;
    }
    let mut gb = board(&rom);
    let mut bus = ExtBusState::default();
    let mut mapping = Cartridge::probe_rom_mapping(&rom).unwrap().unwrap();
    assert_eq!(mapping.name(), "wisdom-tree");
    assert_eq!(gb.cartridge().unwrap().rom_mapping(), Some(mapping));
    for (addr, value, lo, hi) in [(0x0003, 0xa5, 6, 7), (0x0005, 0, 2, 3)] {
        gb.ext_write(&mut bus, addr, value);
        mapping = mapping.after_write(addr, None).unwrap();
        assert_eq!(gb.cartridge().unwrap().rom_mapping(), Some(mapping));
        assert_eq!(mapping.bank_at(0x1000), Some(usize::from(lo)));
        assert_eq!(mapping.bank_at(0x5000), Some(usize::from(hi)));
        assert_eq!(gb.ext_read(&mut bus, 0x1000), lo);
        assert_eq!(gb.ext_read(&mut bus, 0x5000), hi);
    }
}
