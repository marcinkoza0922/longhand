//! Strict input and independent byte limits for web addresses.

use super::{AddressError, WebAddress};
use url::Url;

#[test]
fn rejects_before_browser_normalization() {
    for input in [
        "",
        "example.test",
        "//example.test",
        "ftp://example.test",
        "file:///tmp/x",
        "https:example.test",
        "https:/example.test",
        "https:///example.test",
        "http:////example.test",
        "https://",
        "https://?x",
        "https://#x",
        "https://:443",
        "https://@example.test",
        "https://:@example.test",
        "https://user@example.test",
        "https://user:pw@example.test",
        "https://example.test:",
        "https://example.test:65536",
        "https://example.test:+80",
        "https://example.test:abc",
        "https://[::1",
        "https://::1/",
        "https://example.test/%",
        "https://example.test/%a",
        "https://example.test/%zz",
        "https://example.test/?x=%0g",
        "https://example.test/#%é",
    ] {
        assert_eq!(
            WebAddress::parse(input),
            Err(AddressError::Invalid),
            "{input:?}"
        );
    }
    for ch in [
        '\\', ' ', '\t', '\n', '\r', '\0', '\u{85}', '\u{a0}', '<', '>', '"',
    ]
    .into_iter()
    .chain('\u{202a}'..='\u{202e}')
    .chain('\u{2066}'..='\u{2069}')
    {
        let input = format!("https://example.test/a{ch}b");
        assert_eq!(
            WebAddress::parse(&input),
            Err(AddressError::Invalid),
            "{input:?}"
        );
        assert!(WebAddress::parse_single(&input).is_err());
    }
}

#[test]
fn keeps_spelling_and_serializes_for_the_browser() {
    for (input, browser, host) in [
        (
            "HtTpS://Bücher.test:443/é?q=%2f#part",
            "https://xn--bcher-kva.test/%C3%A9?q=%2f#part",
            "xn--bcher-kva.test",
        ),
        (
            "HTTP://LOCALHOST:8080",
            "http://localhost:8080/",
            "localhost",
        ),
        (
            "http://127.0.0.1:80/?x=@#a",
            "http://127.0.0.1/?x=@#a",
            "127.0.0.1",
        ),
        (
            "https://[0:0:0:0:0:0:0:1]:65535/",
            "https://[::1]:65535/",
            "[::1]",
        ),
    ] {
        let address = WebAddress::parse(input).unwrap();
        assert_eq!(address.supplied(), input);
        assert_eq!(address.browser_url(), browser);
        assert_eq!(address.ascii_host(), host);
    }
}

#[test]
fn only_single_values_trim_outer_whitespace() {
    let input = " \tHTTPS://Example.test/\r\n";
    assert!(WebAddress::parse(input).is_err());
    assert_eq!(
        WebAddress::parse_single(input).unwrap().supplied(),
        "HTTPS://Example.test/"
    );
}

fn boundary_cases() -> [(String, usize, usize, Option<AddressError>); 6] {
    let prefix = "https://example.test/";
    let ascii = |length: usize| format!("{prefix}{}", "a".repeat(length - prefix.len()));
    let unicode = format!("{prefix}{}é", "a".repeat(8165));
    [
        (ascii(8191), 8191, 8191, None),
        (ascii(8192), 8192, 8192, None),
        (ascii(8193), 8193, 8193, Some(AddressError::SuppliedTooLong)),
        (
            ascii(8189).replace(".test/", ".test:443/"),
            8193,
            8189,
            Some(AddressError::SuppliedTooLong),
        ),
        (unicode.clone(), 8188, 8192, None),
        (
            format!("{unicode}a"),
            8189,
            8193,
            Some(AddressError::BrowserTooLong),
        ),
    ]
}

#[test]
fn checks_both_byte_lengths_without_truncating() {
    for (input, supplied_len, browser_len, error) in boundary_cases() {
        assert_eq!(input.len(), supplied_len);
        let serialized = Url::parse(&input).unwrap();
        assert_eq!(serialized.as_str().len(), browser_len);
        let result = WebAddress::parse(&input);
        assert_eq!(WebAddress::parse_single(&format!(" {input} ")), result);
        if let Some(error) = error {
            assert_eq!(result, Err(error));
        } else {
            let address = result.unwrap();
            assert_eq!(address.supplied(), input);
            assert_eq!(address.browser_url(), serialized.as_str());
        }
    }
}
