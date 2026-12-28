use rustyboi_core_lib::{
    cartridge::Cartridge,
    cpu::bus::ExtBusState,
    gb::{Hardware, GB},
    ppu::{BackgroundFetchPhase, FetchDebugEventKind as Kind},
};

fn scene() -> GB {
    let mut rom = vec![0; 0x8000];
    rom[0x143] = 0x80;
    let mut gb = GB::new(Hardware::CGB);
    gb.insert(Cartridge::from_bytes(&rom).unwrap());
    gb.skip_bios();
    let mut bus = ExtBusState::default();
    for (addr, value) in [
        (0xff40, 0),
        (0xff43, 0),
        (0xff42, 0),
        (0xff68, 0x82),
        (0xff69, 0x1f),
        (0xff69, 0),
        (0xff6a, 0x82),
        (0xff6b, 0xe0),
        (0xff6b, 3),
        (0xfe00, 32),
        (0xfe01, 24),
        (0xfe02, 1),
        (0xfe03, 0),
    ] {
        gb.ext_write(&mut bus, addr, value);
    }
    for row in 0..8 {
        gb.ext_write(&mut bus, 0x8000 + row * 2, 0x55);
        gb.ext_write(&mut bus, 0x8010 + row * 2, 0xff);
    }
    gb.ext_write(&mut bus, 0xff40, 0x93);
    gb
}

fn run(gb: &mut GB) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    let mut bus = ExtBusState::default();
    for cycle in 0..(3 * 70_224 / 4) {
        gb.ext_advance(4);
        if cycle % 31 == 0 {
            gb.ext_read(&mut bus, 0x8000);
            gb.ext_read(&mut bus, 0xff69);
        }
        if gb.get_ppu_debug_info().0.frame_ready() {
            frames.push(gb.ext_take_frame().rgb().to_vec());
        }
    }
    frames
}

#[test]
fn passive_fetch_trace_captures_real_actions_without_changing_frames() {
    let mut stock = scene();
    let mut observed = scene();
    observed.set_fetch_debug_events_enabled(true);
    let expected = run(&mut stock);
    assert!(!expected.is_empty());
    assert_eq!(run(&mut observed), expected);
    assert_eq!(stock.ext_now(), observed.ext_now());
    assert!(stock.take_fetch_debug_events().is_empty());
    let trace = observed.take_fetch_debug_events();
    assert!(trace.iter().any(|e| matches!(e.kind, Kind::BgReset { window: false, .. }) && e.fifo_size == 0));
    assert!(trace.iter().any(|e| matches!(e.kind, Kind::BgIdle(_))));
    assert!(trace.iter().any(|e| matches!(e.kind, Kind::SpritePenalty { dots: 6..=11 }) && e.x == 16));
    assert!(trace.windows(2).any(|pair| {
        pair[0].kind == Kind::BgAttempt(BackgroundFetchPhase::Push)
            && pair[1].kind == Kind::PushToFifo
            && pair[1].fifo_size == pair[0].fifo_size + 8
    }));
    for addr in [0x8000, 0xff69] {
        for denied in [false, true] {
            assert!(trace.iter().any(|e| {
                e.addr == Some(addr)
                    && matches!(e.kind, Kind::CpuBusGate { write: false, blocked, .. } if blocked == denied)
            }), "gate {addr:#06x}, blocked={denied}");
        }
    }
}
