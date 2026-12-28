use super::{fetcher, mmio, Ppu};
use crate::ppu::{fifo::BgPixel, BackgroundFetchPhase, FetchDebugEventKind as Kind};

#[test]
fn a_rejected_push_reports_the_actual_unchanged_depth() {
    let mut ppu = Ppu::new();
    let mut mmio = mmio::Mmio::new();
    let lcdc = fetcher::FetcherLcdcState {
        lcdc: 0x91,
        cgb_tile_index_is_tile_data: false,
        or_lcdc: None,
        scy_bus: None,
        scx_bus: None,
    };
    ppu.set_fetch_debug_events_enabled(true);
    for _ in 0..3 {
        assert!(ppu.step_observed_fetcher(&mut mmio, lcdc, fetcher::FetchPos::default()).is_some());
    }
    for _ in 0..9 {
        ppu.fetcher.pixel_fifo.push(BgPixel { color: 0, attrs: 0 });
    }
    assert!(ppu.step_observed_fetcher(&mut mmio, lcdc, fetcher::FetchPos::default()).is_none());
    let events = ppu.take_fetch_debug_events();
    assert_eq!(events[events.len() - 2].kind, Kind::BgAttempt(BackgroundFetchPhase::Push));
    assert_eq!(events[events.len() - 1].kind, Kind::BgStalled(BackgroundFetchPhase::Push));
    assert_eq!(events[events.len() - 1].fifo_size, 9);
    assert_eq!(ppu.fetcher.pixel_fifo.size(), 9);
}
