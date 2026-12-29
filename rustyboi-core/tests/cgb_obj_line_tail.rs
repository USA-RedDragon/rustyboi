use rustyboi_core_lib::{
    cartridge::Cartridge,
    cpu::bus::ExtBusState,
    gb::{GB, Hardware},
    ppu::ColorCorrection,
};

fn write(gb: &mut GB, address: u16, value: u8) {
    let mut bus = ExtBusState::default();
    gb.ext_write(&mut bus, address, value);
    gb.ext_end(&mut bus, 4);
}

fn setup(model: Hardware, x: u8, free: bool) -> GB {
    let mut rom = vec![0; 0x8000];
    rom[0x100] = 0x76;
    rom[0x143] = 0x80;
    let mut gb = GB::new(model);
    gb.insert(Cartridge::from_bytes(&rom).unwrap());
    gb.skip_bios();
    gb.set_cgb_color_conversion(ColorCorrection::Linear);
    for _ in 0..70224 {
        if gb.read_memory(0xff41) & 3 == 1 {
            break;
        }
        gb.ext_advance(4);
    }
    assert_eq!(gb.read_memory(0xff41) & 3, 1);
    write(&mut gb, 0xff40, 0);
    for (address, value) in [(0xff42, 0), (0xff43, 0), (0xff4f, 0)] {
        write(&mut gb, address, value);
    }
    for i in 0..16 {
        write(&mut gb, 0x8000 + i, 0);
        write(&mut gb, 0x8010 + i, 255);
    }
    for bank in [0, 1] {
        write(&mut gb, 0xff4f, bank);
        for i in 0..1024 {
            write(&mut gb, 0x9800 + i, 0);
        }
    }
    write(&mut gb, 0xff4f, 0);
    for (address, value) in [
        (0xff68, 0x80),
        (0xff69, 255),
        (0xff69, 127),
        (0xff6a, 0x86),
        (0xff6b, 0),
        (0xff6b, 0),
    ] {
        write(&mut gb, address, value);
    }
    for i in 0..40u16 {
        let obj = match i {
            0..=7 => [40, 0, 1, 0],
            8 => [if free { 0 } else { 40 }, x, 1, 0],
            9 => [40, 48, 1, 0],
            10 => [40, 24, 1, 0],
            _ => [0; 4],
        };
        for (i_byte, value) in obj.into_iter().enumerate() {
            write(&mut gb, 0xfe00 + 4 * i + i_byte as u16, value);
        }
    }
    write(&mut gb, 0xff40, 0x93);
    gb
}

fn halt_wake(model: Hardware, lcdc: bool) -> u64 {
    let mut gb = setup(model, 168, false);
    for _ in 0..70224 {
        gb.ext_advance(1);
        if gb.read_memory(0xff44) == 24 && gb.read_memory(0xff41) & 3 == 0 {
            break;
        }
    }
    assert_eq!(gb.read_memory(0xff44), 24);
    assert_eq!(gb.read_memory(0xff41) & 3, 0);
    if lcdc {
        write(&mut gb, 0xff40, 0x93);
    } else {
        write(&mut gb, 0xff42, 0);
    }
    write(&mut gb, 0xff45, 26);
    write(&mut gb, 0xff41, 0x40);
    write(&mut gb, 0xff0f, 0);
    write(&mut gb, 0xffff, 2);
    let mut bus = ExtBusState::default();
    assert_eq!(gb.ext_begin(&mut bus), Some(0x76));
    assert!(gb.ext_control(&mut bus, 0x76).is_some());
    for _ in 0..456 {
        if let Some(op) = gb.ext_begin(&mut bus) {
            assert_eq!(op, 0);
            assert_eq!(gb.read_memory(0xff44), 26);
            return gb.ext_now();
        }
    }
    panic!("LYC did not wake HALT");
}

#[test]
fn hblank_lcdc_write_preserves_halt_wake() {
    let wakes = [Hardware::CGB, Hardware::CGBE, Hardware::AGB]
        .map(|model| (halt_wake(model, true), halt_wake(model, false)));
    assert!(wakes.iter().all(|(a, b)| a == b), "wake clocks {wakes:?}");
}

fn capture(model: Hardware, x: u8, free: bool) -> (Vec<u8>, Vec<(u64, u8, u8)>) {
    let mut gb = setup(model, x, free);
    let start = gb.ext_now();
    let mut modes = Vec::new();
    let mut frame = None;
    let mut frames = 0;
    let mut prior = None;
    for dot in 1..(3 * 70224) {
        gb.ext_advance(1);
        let ly = gb.read_memory(0xff44);
        let stat = gb.read_memory(0xff41) & 3;
        if prior != Some((ly, stat)) && (24..32).contains(&ly) {
            if stat == 0 {
                let ppu = gb.get_ppu_debug_info().0;
                assert_eq!(*ppu.get_state(), rustyboi_core_lib::ppu::State::HBlank);
                assert_eq!(ppu.get_x(), 160);
            }
            modes.push((gb.ext_now() - start, ly, stat));
        }
        prior = Some((ly, stat));
        if gb.get_ppu_debug_info().0.frame_ready() {
            frame = Some(gb.ext_take_frame().rgb().to_vec());
            frames += 1;
            if frames == 2 {
                break;
            }
        }
        assert!(dot < 3 * 70224 - 1, "two frames did not complete");
    }
    (frame.unwrap(), modes)
}

#[test]
fn cgb_sprite_stalls_do_not_truncate_the_background() {
    let mut failures = Vec::new();
    for model in [Hardware::CGB, Hardware::CGBE, Hardware::AGB] {
        for (x, free) in [(0, false), (168, false), (0, true)] {
            let (frame, modes) = capture(model, x, free);
            println!("PPU_MODE_TRACE {model:?} {x} {free} {modes:?}");
            for (i, rgb) in frame.chunks_exact(3).enumerate() {
                let (x, y) = (i % 160, i / 160);
                let object = (24..32).contains(&y)
                    && ((40..48).contains(&x) || (free && (16..24).contains(&x)));
                let want = [if object { 0 } else { 255 }; 3];
                if rgb != want {
                    failures.push((model, x, y, want, <[u8; 3]>::try_from(rgb).unwrap()));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "raster mismatch: {} pixels, first {:?}",
        failures.len(),
        failures.first()
    );
}