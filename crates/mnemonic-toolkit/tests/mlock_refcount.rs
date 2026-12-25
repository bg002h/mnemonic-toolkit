//! Separate process: VmLck includes every page pinned by this process.
#![cfg(target_os = "linux")]
use mnemonic_toolkit::mlock::{page_size_for_test, pin_pages_for};

fn locked_kib() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("VmLck:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn shared_page_stays_locked_until_both_pins_drop() {
    let page = page_size_for_test();
    let buf = vec![0u8; page * 2];
    let offset = buf.as_ptr().align_offset(page);
    let before = locked_kib();
    for first in [0, 1] {
        let mut pins = [None, None];
        for i in 0..2 {
            pins[i] = Some(pin_pages_for(&buf[offset + i..offset + i + 1]));
            assert_eq!(locked_kib(), before + page / 1024);
        }
        drop(pins[first].take());
        assert_eq!(locked_kib(), before + page / 1024);
        drop(pins);
        assert_eq!(locked_kib(), before);
    }
}
