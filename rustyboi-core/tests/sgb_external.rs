use rustyboi_core_lib::{
    cartridge::Cartridge,
    cpu::bus::ExtBusState,
    gb::{GB, Hardware},
    input::ButtonState,
};

fn packet(gb: &mut GB, bus: &mut ExtBusState, command: u8, param: u8) {
    let mut packet = [0; 16];
    packet[0] = (command << 3) | 1;
    packet[1] = param;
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
        packet(&mut gb, &mut bus, 0x0b, 0);
        for _ in 0..(6 * 70224 / 4) {
            gb.ext_advance(4);
            if gb.get_ppu_debug_info().0.frame_ready() {
                gb.ext_take_frame();
            }
        }
        packet(&mut gb, &mut bus, 0x0a, 0);
        assert_eq!(
            &gb.get_current_frame().rgb()[24..27],
            &[255, 0, 0],
            "{model:?}: uploaded backdrop"
        );
    }
}
#[test]
fn sgb_player_count_follows_external_requests() {
    for model in [Hardware::SGB, Hardware::SGB2, Hardware::DMG] {
        for allowed in [false, true] {
            let mut gb = GB::new(model);
            let mut rom = vec![0; 0x8000];
            if allowed {
                rom[0x146] = 3;
                rom[0x14b] = 0x33;
            }
            gb.insert(Cartridge::from_bytes(&rom).unwrap());
            gb.skip_bios();
            let mut bus = ExtBusState::default();
            assert_eq!(gb.sgb_player_count(), 1);
            for (param, players) in [(1, 2), (3, 4), (2, 3), (0, 1)] {
                packet(&mut gb, &mut bus, 0x11, param);
                let dot = gb.ext_now();
                let expected = if allowed && model != Hardware::DMG {
                    players
                } else {
                    1
                };
                assert_eq!(
                    gb.sgb_player_count(),
                    expected,
                    "{model:?}, MLT_REQ {param}"
                );
                assert_eq!(gb.ext_now(), dot, "host query changed the clock");
            }
        }
    }
}

#[test]
fn sgb_controller_input_is_independent_when_requested() {
    for model in [Hardware::SGB, Hardware::SGB2] {
        let mut gb = GB::new(model);
        let mut rom = vec![0; 0x8000];
        rom[0x146] = 3;
        rom[0x14b] = 0x33;
        gb.insert(Cartridge::from_bytes(&rom).unwrap());
        gb.skip_bios();
        let mut bus = ExtBusState::default();
        packet(&mut gb, &mut bus, 0x11, 1);
        gb.set_input_state(ButtonState {
            a: true,
            ..Default::default()
        });
        for _ in 0..2 {
            gb.ext_write(&mut bus, 0xff00, 0x10);
            assert_eq!(gb.ext_read(&mut bus, 0xff00) & 0x0f, 0x0e);
            gb.ext_write(&mut bus, 0xff00, 0x30);
        }
        assert!(gb.set_pad_state(
            1,
            ButtonState {
                b: true,
                ..Default::default()
            }
        ));
        assert!(!gb.set_pad_state(4, ButtonState::default()));
        for _ in 0..2 {
            let slot = 0x0f - (gb.ext_read(&mut bus, 0xff00) & 0x0f);
            gb.ext_write(&mut bus, 0xff00, 0x10);
            assert_eq!(
                gb.ext_read(&mut bus, 0xff00) & 0x0f,
                0x0f ^ (1 << slot),
                "{model:?}: slot {slot}"
            );
            gb.ext_write(&mut bus, 0xff00, 0x30);
        }
    }
}
#[cfg(feature = "savestate")]
#[test]
fn saved_sgb_state_keeps_the_layout_and_rebinds_host_pads() {
    for model in [Hardware::SGB, Hardware::SGB2] {
        let mut gb = GB::new(model);
        let mut rom = vec![0; 0x8000];
        rom[0x146] = 3;
        rom[0x14b] = 0x33;
        gb.insert(Cartridge::from_bytes(&rom).unwrap());
        gb.skip_bios();
        let mut bus = ExtBusState::default();
        packet(&mut gb, &mut bus, 0x11, 3);
        let shared = gb.to_state_bytes().unwrap();
        assert!(gb.set_pad_state(1, ButtonState::default()));
        let independent = gb.to_state_bytes().unwrap();
        assert_eq!(
            shared, independent,
            "host-only routing must not change state bytes"
        );

        let mut gb = GB::from_state_bytes(&shared).unwrap();
        assert!(gb.reattach_rom(&rom));
        let start = gb.ext_now();
        assert!(gb.set_pad_state(
            0,
            ButtonState {
                a: true,
                ..Default::default()
            }
        ));
        assert_eq!(gb.ext_now(), start);
        let mut bus = ExtBusState::default();
        for _ in 0..4 {
            gb.ext_write(&mut bus, 0xff00, 0x10);
            assert_eq!(
                gb.ext_read(&mut bus, 0xff00) & 0x0f,
                0x0e,
                "{model:?}: slot zero alone mirrors"
            );
            gb.ext_write(&mut bus, 0xff00, 0x30);
        }
        let buttons = [
            ButtonState {
                a: true,
                ..Default::default()
            },
            ButtonState {
                b: true,
                ..Default::default()
            },
            ButtonState {
                select: true,
                ..Default::default()
            },
            ButtonState {
                start: true,
                ..Default::default()
            },
        ];
        let start = gb.ext_now();
        for (slot, state) in buttons.into_iter().enumerate() {
            assert!(gb.set_pad_state(u32::try_from(slot).unwrap(), state));
        }
        assert_eq!(gb.ext_now(), start);
        for _ in 0..4 {
            let slot = 0x0f - (gb.ext_read(&mut bus, 0xff00) & 0x0f);
            gb.ext_write(&mut bus, 0xff00, 0x10);
            assert_eq!(
                gb.ext_read(&mut bus, 0xff00) & 0x0f,
                0x0f ^ (1 << slot),
                "{model:?}: rebound slot {slot}"
            );
            gb.ext_write(&mut bus, 0xff00, 0x30);
        }
    }
}
