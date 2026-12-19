// SPDX-License-Identifier: AGPL-3.0-only

const TOKEN_LENGTH: usize = 64;
const TOKEN_MARKER: &str = "#token=";

pub fn token_from(message: &str) -> String {
    let decoded = decode_quoted_printable(message);
    let start = decoded.find(TOKEN_MARKER).unwrap() + TOKEN_MARKER.len();
    decoded[start..start + TOKEN_LENGTH].to_owned()
}

pub fn decode_quoted_printable(message: &str) -> String {
    let bytes = message.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'=' {
            decoded.push(bytes[index]);
            index += 1;
        } else if bytes[index + 1..].starts_with(b"\r\n") {
            index += 3;
        } else if let Some(byte) = message
            .get(index + 1..index + 3)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            decoded.push(byte);
            index += 3;
        } else {
            decoded.push(b'=');
            index += 1;
        }
    }
    String::from_utf8(decoded).unwrap()
}
