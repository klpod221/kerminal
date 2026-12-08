// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

/// Incremental UTF-8 decoder that buffers incomplete characters across chunk boundaries.
#[derive(Default)]
pub struct IncrementalUtf8Decoder {
    buffer: Vec<u8>,
}

impl IncrementalUtf8Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode the input bytes, returning a valid UTF-8 string and buffering any trailing incomplete sequence.
    pub fn decode(&mut self, data: &[u8]) -> String {
        if self.buffer.is_empty() {
            match std::str::from_utf8(data) {
                Ok(s) => return s.to_string(),
                Err(e) if e.error_len().is_none() => {
                    let valid_len = e.valid_up_to();
                    let result =
                        unsafe { std::str::from_utf8_unchecked(&data[..valid_len]) }.to_string();
                    self.buffer.extend_from_slice(&data[valid_len..]);
                    return result;
                }
                Err(_) => {}
            }
        }

        self.buffer.extend_from_slice(data);
        let mut out = String::new();
        let mut pos = 0;

        while pos < self.buffer.len() {
            match std::str::from_utf8(&self.buffer[pos..]) {
                Ok(valid) => {
                    out.push_str(valid);
                    pos = self.buffer.len();
                    break;
                }
                Err(e) => {
                    let valid_len = e.valid_up_to();
                    if valid_len > 0 {
                        let valid = unsafe {
                            std::str::from_utf8_unchecked(&self.buffer[pos..pos + valid_len])
                        };
                        out.push_str(valid);
                        pos += valid_len;
                    }
                    if let Some(err_len) = e.error_len() {
                        // Replace only the invalid bytes and continue scanning so any valid
                        // incomplete multi-byte sequence at the tail is preserved.
                        out.push('\u{FFFD}');
                        pos += err_len;
                    } else {
                        break;
                    }
                }
            }
        }

        if pos >= self.buffer.len() {
            self.buffer.clear();
        } else if pos > 0 {
            self.buffer.drain(..pos);
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::IncrementalUtf8Decoder;

    #[test]
    fn preserves_trailing_incomplete_multibyte_after_invalid_byte() {
        let mut dec = IncrementalUtf8Decoder::new();
        // Invalid 0xFF followed by first 2 bytes of '€' (E2 82 AC)
        let first = [0xFFu8, 0xE2, 0x82];
        assert_eq!(dec.decode(&first), "\u{FFFD}");
        assert_eq!(dec.decode(&[0xAC]), "€");
    }
}
