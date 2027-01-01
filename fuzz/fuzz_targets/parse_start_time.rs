#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let parsed = portview_core::fuzz::fuzz_parse_start_time(data);
    std::hint::black_box(parsed);
});
