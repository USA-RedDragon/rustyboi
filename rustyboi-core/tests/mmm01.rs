use rustyboi_core_lib::cartridge::Cartridge;
use rustyboi_core_lib::cpu::bus::ExtBusState;
use rustyboi_core_lib::gb::{GB, Hardware};

const LOGO: [u8; 48] = [
    0xce, 0xed, 0x66, 0x66, 0xcc, 0x0d, 0x00, 0x0b, 0x03, 0x73, 0x00, 0x83, 0x00, 0x0c, 0x00, 0x0d,
    0x00, 0x08, 0x11, 0x1f, 0x88, 0x89, 0x00, 0x0e, 0xdc, 0xcc, 0x6e, 0xe6, 0xdd, 0xdd, 0xd9, 0x99,
    0xbb, 0xbb, 0x67, 0x63, 0x6e, 0x0e, 0xec, 0xcc, 0xdd, 0xdc, 0x99, 0x9f, 0xbb, 0xb9, 0x33, 0x3e,
];

fn board(banks: usize, size: u8) -> GB {
    let mut rom = vec![0; banks * 0x4000];
    for bank in 0..banks {
        rom[bank * 0x4000] = u8::try_from(bank).unwrap();
    }
    rom[0x104..0x134].copy_from_slice(&LOGO);
    let menu = (banks - 2) * 0x4000;
    rom[menu + 0x104..menu + 0x134].copy_from_slice(&LOGO);
    rom[menu + 0x147..menu + 0x14a].copy_from_slice(&[0x0d, size, 4]);
    rom[menu + 0x14d] = rom[menu + 0x134..menu + 0x14d]
        .iter()
        .fold(0u8, |sum, &byte| sum.wrapping_sub(byte).wrapping_sub(1));
    let mut gb = GB::new(Hardware::DMG);
    gb.insert(Cartridge::from_bytes(&rom).unwrap());
    gb.skip_bios();
    gb
}

#[test]
fn menu_pair_latches_game_base_and_banked_ram() {
    let mut gb = board(16, 3);
    let mut bus = ExtBusState::default();
    assert_eq!(gb.ext_read(&mut bus, 0), 14, "menu starts in the last pair");
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 15);
    gb.ext_write(&mut bus, 0x2000, 4);
    gb.ext_write(&mut bus, 0x6000, 8);
    gb.ext_write(&mut bus, 0x4000, 6);
    gb.ext_write(&mut bus, 0, 0x20);
    assert_eq!(gb.ext_read(&mut bus, 0), 14);
    gb.ext_write(&mut bus, 0, 0x6a);
    assert_eq!(gb.ext_read(&mut bus, 0), 4);
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 5);
    gb.ext_write(&mut bus, 0x2000, 2);
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 6);
    gb.ext_write(&mut bus, 0xa000, 0xa6);
    gb.ext_write(&mut bus, 0x6000, 1);
    gb.ext_write(&mut bus, 0x4000, 1);
    gb.ext_write(&mut bus, 0xbfff, 0x5a);
    gb.ext_write(&mut bus, 0x4000, 0);
    assert_eq!(gb.ext_read(&mut bus, 0xbfff), 0xff);
    assert_eq!(gb.ext_read(&mut bus, 0xa000), 0xa6);
    gb.ext_write(&mut bus, 0x4000, 1);
    assert_eq!(gb.ext_read(&mut bus, 0xbfff), 0x5a);
    gb.ext_write(&mut bus, 0, 0);
    assert_eq!(gb.ext_read(&mut bus, 0xbfff), 0xff);
    assert_eq!(gb.ext_read(&mut bus, 0), 4);
}

#[test]
fn menu_first_dump_keeps_physical_addresses_before_and_after_lock() {
    for kind in 0x0b..=0x0d {
        let mut rom = vec![0; 0x40000];
        for bank in 0u8..16 {
            rom[usize::from(bank) * 0x4000 + 0x100] = bank;
        }
        rom[0x104..0x134].copy_from_slice(&LOGO);
        rom[0x147..0x14a].copy_from_slice(&[kind, 3, 4]);
        rom[0x14d] = rom[0x134..0x14d]
            .iter()
            .fold(0u8, |sum, &byte| sum.wrapping_sub(byte).wrapping_sub(1));
        let mapping = Cartridge::probe_rom_mapping(&rom).unwrap().unwrap();
        assert_eq!(mapping.bank_at(0x100), Some(0));
        assert_eq!(mapping.bank_at(0x4100), Some(1));
        let mut gb = GB::new(Hardware::DMG);
        gb.insert(Cartridge::from_bytes(&rom).unwrap());
        gb.skip_bios();
        let mut bus = ExtBusState::default();
        assert_eq!(gb.ext_read(&mut bus, 0x100), 0);
        assert_eq!(gb.ext_read(&mut bus, 0x4100), 1);
        let mapping = mapping.after_write(0, Some(0x40)).unwrap();
        gb.ext_write(&mut bus, 0, 0x40);
        assert_eq!(mapping.bank_at(0x100), Some(2));
        assert_eq!(mapping.bank_at(0x4100), Some(3));
        assert_eq!(gb.ext_read(&mut bus, 0x100), 2);
        assert_eq!(gb.ext_read(&mut bus, 0x4100), 3);
        gb.reset();
        bus = ExtBusState::default();
        assert_eq!(gb.ext_read(&mut bus, 0x100), 0);
        assert_eq!(gb.ext_read(&mut bus, 0x4100), 1);

        rom[0x14d] ^= 1;
        assert!(Cartridge::probe_rom_mapping(&rom).unwrap().is_none());
        gb.insert(Cartridge::from_bytes(&rom).unwrap());
        gb.skip_bios();
        assert_eq!(gb.ext_read(&mut bus, 0x100), 0);
        assert_eq!(gb.ext_read(&mut bus, 0x4100), 1);
        gb.ext_write(&mut bus, 0, 0x40);
        assert_eq!(gb.ext_read(&mut bus, 0x100), 0);
        assert_eq!(gb.ext_read(&mut bus, 0x4100), 1);
    }
}

#[test]
fn multiplex_swaps_rom_mid_and_ram_low_and_mode_can_lock() {
    let mut gb = board(128, 6);
    let mut bus = ExtBusState::default();
    gb.ext_write(&mut bus, 0x2000, 0x20);
    gb.ext_write(&mut bus, 0x6000, 0x40);
    gb.ext_write(&mut bus, 0x4000, 0x42);
    gb.ext_write(&mut bus, 0, 0x4a);
    assert_eq!(gb.ext_read(&mut bus, 0), 0);
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 65);
    gb.ext_write(&mut bus, 0xa000, 0x93);
    gb.ext_write(&mut bus, 0x6000, 1);
    assert_eq!(gb.ext_read(&mut bus, 0), 0);
    gb.ext_write(&mut bus, 0x4000, 1);
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 33);
    assert_eq!(gb.ext_read(&mut bus, 0xa000), 0x93);
}
