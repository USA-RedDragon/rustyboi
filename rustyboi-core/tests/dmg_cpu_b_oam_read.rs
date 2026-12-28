//! DMG-CPU B hardware data: https://github.com/LIJI32/SameBoy/discussions/750
//! Bus schedule: https://github.com/msinger/dmg-sim/blob/master/sim-tests/oam-bug.s

use rustyboi_core_lib::gb::{GB, Hardware};

fn initial_oam() -> [u8; 160] {
    std::array::from_fn(|i| 0x0c + i as u8)
}

fn after_pop(gb: &mut GB, extra_mcycles: u64) -> [u8; 160] {
    let mut bus = Default::default();
    gb.ext_write(&mut bus, 0xff40, 0);
    for (i, value) in initial_oam().into_iter().enumerate() {
        gb.ext_write(&mut bus, 0xfe00 + i as u16, value);
    }
    gb.ext_write(&mut bus, 0xff40, 0x80);
    gb.ext_advance((113 + extra_mcycles) * 4);
    gb.ext_read(&mut bus, 0xfdff);
    gb.ext_read(&mut bus, 0xfe00);
    std::array::from_fn(|i| gb.read_memory(0xfe00 + i as u16))
}

#[test]
fn dmg_cpu_b_pop_on_second_to_third_scan_row() {
    let mut want = initial_oam();
    for row in want[..24].as_chunks_mut::<8>().0 {
        row.copy_from_slice(&[0x1c, 0x1d, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b]);
    }
    let mut gb = GB::new(Hardware::DMG);
    assert_eq!(after_pop(&mut gb, 0), initial_oam());
    gb.set_dmg_cpu_b_oam_read(true);
    assert_eq!(after_pop(&mut gb, 0), want);
    gb.reset();
    assert_eq!(after_pop(&mut gb, 0), want);
    gb.set_dmg_cpu_b_oam_read(false);
    assert_eq!(after_pop(&mut gb, 0), initial_oam());
}

#[test]
fn dmg_cpu_b_pop_one_machine_cycle_later() {
    let mut want = initial_oam();
    let first_word = 0x1d1c_u16 | (0x2524 & 0x2120);
    for row in want[16..32].as_chunks_mut::<8>().0 {
        row[..2].copy_from_slice(&first_word.to_le_bytes());
        row[2..].copy_from_slice(&[0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23]);
    }
    let mut gb = GB::new(Hardware::DMG);
    gb.set_dmg_cpu_b_oam_read(true);
    assert_eq!(after_pop(&mut gb, 1), want);
}

#[test]
fn dmg_cpu_b_quirk_does_not_affect_other_models() {
    for hw in [
        Hardware::DMG0,
        Hardware::MGB,
        Hardware::SGB,
        Hardware::SGB2,
        Hardware::CGB0,
        Hardware::CGBB,
        Hardware::CGB,
        Hardware::CGBE,
        Hardware::AGB,
    ] {
        let mut gb = GB::new(hw);
        let stock = after_pop(&mut gb, 0);
        gb.set_dmg_cpu_b_oam_read(true);
        assert_eq!(after_pop(&mut gb, 0), stock, "{hw:?}: opt-in ignored");
    }
}
