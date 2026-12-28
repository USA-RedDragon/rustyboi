use rustyboi_core_lib::cartridge::Cartridge;
use rustyboi_core_lib::cpu::bus::ExtBusState;
use rustyboi_core_lib::gb::{GB, Hardware};

#[test]
fn configure_copies_the_latch_into_both_rom_addresses_without_remapping_sram() {
    let mut rom = vec![0xff; 0x40000];
    for bank in 0u8..16 {
        rom[usize::from(bank) * 0x4000] = bank;
    }
    rom[0x143..0x14b].copy_from_slice(&[0, 0, 0, 0, 0x1b, 3, 3, 0xe1]);
    let mut gb = GB::new(Hardware::DMG);
    gb.insert(Cartridge::from_bytes(&rom).unwrap());
    gb.skip_bios();
    let mut bus = ExtBusState::default();
    assert_eq!(gb.ext_read(&mut bus, 0), 0);
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 1);
    gb.ext_write(&mut bus, 0, 0x0a);
    gb.ext_write(&mut bus, 0x4000, 2);
    gb.ext_write(&mut bus, 0xa000, 0x3a);

    gb.ext_write(&mut bus, 0x2000, 8);
    gb.ext_write(&mut bus, 0x7000, 0);
    assert_eq!(gb.ext_read(&mut bus, 0), 0);
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 8);
    gb.ext_write(&mut bus, 0x1000, 0xa5);
    gb.ext_write(&mut bus, 0x1000, 0x7b);
    gb.ext_write(&mut bus, 0x7000, 0x21);
    assert_eq!(
        gb.ext_read(&mut bus, 0),
        8,
        "EMS OR mask reaches the lower window"
    );
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 8);
    gb.ext_write(&mut bus, 0x1000, 0x98);
    gb.ext_write(&mut bus, 0x2000, 3);
    gb.ext_write(&mut bus, 0x7000, 0);
    assert_eq!(gb.ext_read(&mut bus, 0), 8);
    assert_eq!(gb.ext_read(&mut bus, 0x4000), 11);
    assert_eq!(gb.ext_read(&mut bus, 0xa000), 0x3a);
    gb.ext_write(&mut bus, 0x4000, 1);
    assert_eq!(gb.ext_read(&mut bus, 0xa000), 0xff);
}
