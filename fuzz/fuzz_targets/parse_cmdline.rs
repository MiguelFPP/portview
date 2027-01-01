#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let line = portview_core::fuzz::fuzz_parse_cmdline(data);
    assert!(!line.as_bytes().contains(&0), "cmdline contains NUL");
    std::hint::black_box(line);
});
