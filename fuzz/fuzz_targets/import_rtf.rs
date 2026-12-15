//! The `import_rtf` target of `crates/longhand-fuzz`.
#![no_main]
libfuzzer_sys::fuzz_target!(|data: &[u8]| longhand_fuzz::run("import_rtf", data));
