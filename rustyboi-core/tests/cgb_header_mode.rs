use rustyboi_core_lib::{
    cartridge::Cartridge,
    cpu::bus::ExtBusState,
    gb::{GB, Hardware},
};

#[test]
fn header_bit_seven_selects_cgb_for_non_pgb_modes() {
    for (header, expected_vbk) in [
        (0x80, 0xFF),
        (0xC0, 0xFF),
        (0x81, 0xFF),
        (0xC1, 0xFF),
        (0x01, 0xFE),
        (0x84, 0xFE),
    ] {
        let mut rom = vec![0; 0x8000];
        rom[0x143] = header;
        let mut gb = GB::new(Hardware::CGB);
        gb.insert(Cartridge::from_bytes(&rom).unwrap());
        gb.skip_bios();
        let mut bus = ExtBusState::default();
        gb.ext_write(&mut bus, 0xFF4F, 1);
        assert_eq!(
            gb.ext_read(&mut bus, 0xFF4F),
            expected_vbk,
            "header ${header:02X}"
        );
    }
}
