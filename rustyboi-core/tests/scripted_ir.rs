use rustyboi_core_lib::cartridge::Cartridge;
use rustyboi_core_lib::cpu::bus::ExtBusState;
use rustyboi_core_lib::gb::{GB, Hardware};
use rustyboi_core_lib::ir::IrPort;

fn board(hardware: Hardware, cgb: bool, kind: u8) -> GB {
    let mut rom = vec![0; 0x8000];
    rom[0x143] = if cgb { 0x80 } else { 0 };
    rom[0x147] = kind;
    rom[0x149] = 2;
    let mut gb = GB::new(hardware);
    gb.insert(Cartridge::from_bytes(&rom).unwrap());
    gb.skip_bios();
    gb
}

#[test]
fn handheld_port_samples_only_its_peer_when_enabled() {
    let mut gb = board(Hardware::CGB, true, 0);
    let mut bus = ExtBusState::default();
    let peer = gb.attach_scripted_ir(IrPort::Handheld).unwrap();
    assert!(!peer.emitter());
    peer.set_emitter(true);
    gb.ext_write(&mut bus, 0xff56, 1);
    assert!(peer.emitter());
    assert_eq!(gb.ext_read(&mut bus, 0xff56), 0x3f);
    gb.ext_write(&mut bus, 0xff56, 0xc1);
    assert_eq!(gb.ext_read(&mut bus, 0xff56), 0xfd);
    peer.set_emitter(false);
    assert_eq!(gb.ext_read(&mut bus, 0xff56), 0xff);
    gb.ext_write(&mut bus, 0xff56, 0xc0);
    assert!(!peer.emitter());
    peer.set_emitter(true);
    drop(peer);
    assert_eq!(gb.ext_read(&mut bus, 0xff56), 0xfe);

    let mut dmg = board(Hardware::CGB, false, 0);
    assert!(dmg.attach_scripted_ir(IrPort::Handheld).is_none());
    dmg.ext_write(&mut bus, 0xff56, 0xc0);
    assert_eq!(dmg.ext_read(&mut bus, 0xff56), 0xff);
}

#[test]
fn cartridge_port_is_independent_and_preserves_the_ram_mux() {
    for kind in [0xff, 0xfe] {
        let mut gb = board(Hardware::CGB, true, kind);
        let mut bus = ExtBusState::default();
        let rp = gb.attach_scripted_ir(IrPort::Handheld).unwrap();
        let cart = gb.attach_scripted_ir(IrPort::Cartridge).unwrap();
        gb.ext_write(&mut bus, 0xff56, 0xc0);
        gb.ext_write(&mut bus, 0, 0x0a);
        gb.ext_write(&mut bus, 0xa000, 0x2c);
        gb.ext_write(&mut bus, 0, 0x0e);
        let idle = gb.ext_read(&mut bus, 0xa000);
        assert_eq!(idle & 1, 0);
        if kind == 0xff {
            assert_eq!(idle, 0xc0);
        }
        rp.set_emitter(true);
        assert_eq!(gb.ext_read(&mut bus, 0xff56), 0xfc);
        assert_eq!(gb.ext_read(&mut bus, 0xa000), idle);
        rp.set_emitter(false);
        cart.set_emitter(true);
        assert_eq!(gb.ext_read(&mut bus, 0xff56), 0xfe);
        assert_eq!(gb.ext_read(&mut bus, 0xbfff), idle | 1);
        gb.ext_write(&mut bus, 0xbfff, 0x81);
        assert!(cart.emitter());
        assert!(!rp.emitter());
        gb.ext_write(&mut bus, 0xa000, 0);
        assert!(!cart.emitter());
        gb.ext_write(&mut bus, 0, 0x0a);
        assert_eq!(gb.ext_read(&mut bus, 0xa000), 0x2c);
    }
}
