use rustyboi_core_lib::{
    cartridge::Cartridge,
    cpu::bus::ExtBusState,
    gb::{Hardware, GB},
    ppu::ColorCorrection,
};

fn overlap(hardware: Hardware, cgb: bool, initial_priority: u8) -> (GB, ExtBusState) {
    let mut rom = vec![0; 0x8000];
    rom[0x143] = if cgb { 0x80 } else { 0 };
    let mut gb = GB::new(hardware);
    gb.insert(Cartridge::from_bytes(&rom).unwrap());
    gb.set_cgb_color_conversion(ColorCorrection::Linear);
    let mut bus = ExtBusState::default();
    if cgb {
        gb.ext_write(&mut bus, 0xff6c, initial_priority);
        gb.ext_write(&mut bus, 0xff50, 1);
    } else {
        gb.skip_bios();
        gb.ext_write(&mut bus, 0xff6c, initial_priority);
    }
    gb.ext_write(&mut bus, 0xff40, 0);
    for addr in [0xff42, 0xff43] {
        gb.ext_write(&mut bus, addr, 0);
    }
    gb.ext_write(&mut bus, 0xff47, 0xe4);
    gb.ext_write(&mut bus, 0xff48, 0xe4);
    for row in 0..8 {
        gb.ext_write(&mut bus, 0x8010 + 2 * row, 0xff);
        gb.ext_write(&mut bus, 0x8021 + 2 * row, 0xff);
        gb.ext_write(&mut bus, 0x8030 + 2 * row, 0);
        gb.ext_write(&mut bus, 0x8031 + 2 * row, 0);
    }
    if cgb {
        for (port, byte) in [(0xff68, 0x80), (0xff69, 0xff), (0xff69, 0x7f)] {
            gb.ext_write(&mut bus, port, byte);
        }
        gb.ext_write(&mut bus, 0xff6a, 0x82);
        for value in [0x1f, 0, 0xe0, 3] {
            gb.ext_write(&mut bus, 0xff6b, value);
        }
    }
    for (i, value) in [32, 28, 1, 0, 32, 24, 2, 0, 48, 28, 3, 0, 48, 28, 2, 0]
        .into_iter()
        .enumerate()
    {
        gb.ext_write(&mut bus, 0xfe00 + u16::try_from(i).unwrap(), value);
    }
    gb.ext_write(&mut bus, 0xff40, 0x93);
    (gb, bus)
}

fn displayed(gb: &mut GB) -> Vec<u8> {
    let mut pixels = None;
    for _ in 0..(5 * 70_224 / 4) {
        gb.ext_advance(4);
        if gb.get_ppu_debug_info().0.frame_ready() {
            pixels = Some(gb.ext_take_frame().rgb().to_vec());
        }
    }
    pixels.unwrap()
}

fn pixel(rgb: &[u8], x: usize, y: usize) -> &[u8] {
    let offset = (160 * y + x) * 3;
    &rgb[offset..offset + 3]
}

#[test]
fn native_boot_priority_selects_between_crossed_x_and_oam_order() {
    for (value, expected) in [(0, [255, 0, 0]), (0xff, [0, 255, 0])] {
        let (mut gb, mut bus) = overlap(Hardware::CGB, true, value);
        assert_eq!(gb.ext_read(&mut bus, 0xff6c), 0xfe | (value & 1));
        let frame = displayed(&mut gb);
        assert_eq!(pixel(&frame, 16, 16), &[0, 255, 0]);
        assert_eq!(pixel(&frame, 24, 16), &[255, 0, 0]);
        assert_eq!(
            pixel(&frame, 20, 16),
            &expected,
            "OPRI bit zero {value:#04x}"
        );
        assert_eq!(
            pixel(&frame, 20, 32),
            &[0, 255, 0],
            "transparent earlier object"
        );
    }
}

#[test]
fn non_color_modes_keep_leftmost_priority() {
    for hardware in [Hardware::DMG, Hardware::CGB] {
        let mut frames = Vec::new();
        for value in [0, 0xff] {
            let (mut gb, mut bus) = overlap(hardware, false, value);
            assert_eq!(gb.ext_read(&mut bus, 0xff6c), 0xff);
            let frame = displayed(&mut gb);
            assert_ne!(pixel(&frame, 16, 16), pixel(&frame, 24, 16));
            assert_eq!(pixel(&frame, 20, 16), pixel(&frame, 16, 16));
            frames.push(frame);
        }
        assert_eq!(frames[0], frames[1]);
    }
}
