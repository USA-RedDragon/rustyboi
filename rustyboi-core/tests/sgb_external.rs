use rustyboi_core_lib::{
    cartridge::Cartridge,
    cpu::bus::ExtBusState,
    gb::{GB, Hardware},
};

fn packet(gb: &mut GB, bus: &mut ExtBusState, command: u8) {
    let mut packet = [0; 16];
    packet[0] = (command << 3) | 1;
    for select in [0, 0x30] {
        gb.ext_write(bus, 0xff00, select);
    }
    for byte in packet {
        for bit in 0..8 {
            gb.ext_write(
                bus,
                0xff00,
                if byte & (1 << bit) == 0 { 0x20 } else { 0x10 },
            );
            gb.ext_write(bus, 0xff00, 0x30);
        }
    }
    gb.ext_write(bus, 0xff00, 0x20);
    gb.ext_write(bus, 0xff00, 0x30);
}

#[test]
fn external_frame_presents_uploaded_system_palette() {
    for model in [Hardware::SGB, Hardware::SGB2] {
        let mut gb = GB::new(model);
        let mut rom = vec![0; 0x8000];
        rom[0x146] = 3;
        rom[0x14b] = 0x33;
        gb.insert(Cartridge::from_bytes(&rom).unwrap());
        gb.skip_bios();
        let mut bus = ExtBusState::default();
        gb.ext_write(&mut bus, 0xff40, 0);
        gb.ext_write(&mut bus, 0xff42, 0);
        gb.ext_write(&mut bus, 0xff43, 0);
        gb.ext_write(&mut bus, 0xff47, 0xe4);
        for (i, byte) in [0x1f, 0, 0xe0, 3, 0, 0x7c, 0xff, 0x7f]
            .into_iter()
            .enumerate()
        {
            gb.ext_write(&mut bus, 0x8000 + u16::try_from(i).unwrap(), byte);
        }
        for t in 0..256u16 {
            gb.ext_write(&mut bus, 0x9800 + 32 * (t / 20) + t % 20, t as u8);
        }
        gb.ext_write(&mut bus, 0xff40, 0x91);
        packet(&mut gb, &mut bus, 0x0b);
        for _ in 0..(6 * 70224 / 4) {
            gb.ext_advance(4);
            if gb.get_ppu_debug_info().0.frame_ready() {
                gb.ext_take_frame();
            }
        }
        packet(&mut gb, &mut bus, 0x0a);
        assert_eq!(
            &gb.get_current_frame().rgb()[24..27],
            &[255, 0, 0],
            "{model:?}: uploaded backdrop"
        );
    }
}
