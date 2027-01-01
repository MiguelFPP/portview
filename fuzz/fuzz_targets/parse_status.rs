#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let stats = portview_core::fuzz::fuzz_parse_status(data);
    std::hint::black_box(stats);
});
