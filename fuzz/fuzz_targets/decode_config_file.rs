#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let valid = portview_core::fuzz::fuzz_decode_config(data);
    std::hint::black_box(valid);
});
