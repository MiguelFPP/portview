#![no_main]

use libfuzzer_sys::fuzz_target;
use portview_core::textsafe::sanitize;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let cleaned = sanitize(&text);
    assert_eq!(sanitize(&cleaned), cleaned, "sanitize is not idempotent");
    std::hint::black_box(cleaned);
});
