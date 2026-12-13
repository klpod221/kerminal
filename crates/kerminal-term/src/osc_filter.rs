// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded OSC input filter that buffers `ESC ] ...` payloads before the VTE parser.
//! Oversized OSC sequences are cleanly aborted with `CAN` (`0x18`) and discarded until
//! their terminator (`BEL` or `ST`) so malformed output cannot stall or exhaust memory.

pub const MAX_OSC_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Default)]
enum State {
    #[default]
    Ground,
    Escape,
    Osc,
    Discard,
    DiscardEscape,
}

/// Stateful per-session filter preserving state across streaming output chunks.
#[derive(Default)]
pub struct OscInputFilter {
    state: State,
    payload: Vec<u8>,
}

impl OscInputFilter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance<'a>(&mut self, bytes: &'a [u8]) -> std::borrow::Cow<'a, [u8]> {
        if matches!(self.state, State::Ground) && !bytes.contains(&0x1b) {
            return std::borrow::Cow::Borrowed(bytes);
        }
        let mut output = Vec::with_capacity(bytes.len().min(MAX_OSC_BYTES));
        for byte in bytes.iter().copied() {
            match self.state {
                State::Ground => {
                    output.push(byte);
                    if byte == 0x1b {
                        self.state = State::Escape;
                    }
                }
                State::Escape => match byte {
                    b']' => {
                        self.payload.clear();
                        self.state = State::Osc;
                    }
                    0x00..=0x17 | 0x19 | 0x1b | 0x1c..=0x1f | 0x7f..=0xff => {
                        output.push(byte);
                    }
                    _ => {
                        output.push(byte);
                        self.state = State::Ground;
                    }
                },
                State::Osc => match byte {
                    0x07 | 0x18 | 0x1a | 0x1b => {
                        output.push(b']');
                        output.extend_from_slice(&self.payload);
                        output.push(byte);
                        self.payload.clear();
                        self.state = if byte == 0x1b {
                            State::Escape
                        } else {
                            State::Ground
                        };
                    }
                    _ if self.payload.len() < MAX_OSC_BYTES => self.payload.push(byte),
                    _ => {
                        self.payload.clear();
                        output.push(0x18);
                        self.state = State::Discard;
                    }
                },
                State::Discard => match byte {
                    0x07 => self.state = State::Ground,
                    0x1b => self.state = State::DiscardEscape,
                    _ => {}
                },
                State::DiscardEscape => match byte {
                    b'\\' | 0x07 => self.state = State::Ground,
                    0x1b => {}
                    _ => self.state = State::Discard,
                },
            }
        }
        std::borrow::Cow::Owned(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_uses_zero_alloc_borrowed_fast_path() {
        let mut filter = OscInputFilter::new();
        let input = b"1\n2\n3\n4\n5\n";
        assert!(matches!(
            filter.advance(input),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn normal_osc_passes_through_unchanged() {
        let mut filter = OscInputFilter::new();
        let input = b"hi \x1b]0;My Title\x07 bye";
        assert_eq!(filter.advance(input).as_ref(), input);
    }

    #[test]
    fn split_osc_across_chunks_is_preserved() {
        let mut filter = OscInputFilter::new();
        let part1 = filter.advance(b"a\x1b]2;hel").into_owned();
        let part2 = filter.advance(b"lo\x1b\\b").into_owned();
        assert_eq!(part1, b"a\x1b");
        assert_eq!(part2, b"]2;hello\x1b\\b");
    }

    #[test]
    fn oversized_osc_is_aborted_and_subsequent_text_survives() {
        let mut filter = OscInputFilter::new();
        let mut input = Vec::new();
        input.extend_from_slice(b"before\x1b]0;");
        input.resize(input.len() + MAX_OSC_BYTES + 128, b'A');
        input.extend_from_slice(b"\x07after");

        let out = filter.advance(&input);
        assert_eq!(out.as_ref(), b"before\x1b\x18after");
    }

    #[test]
    fn oversized_osc_terminated_by_st_recovers() {
        let mut filter = OscInputFilter::new();
        let mut input = Vec::new();
        input.extend_from_slice(b"\x1b]8;;");
        input.resize(input.len() + MAX_OSC_BYTES + 10, b'x');
        input.extend_from_slice(b"\x1b\\ok");

        let out = filter.advance(&input);
        assert_eq!(out.as_ref(), b"\x1b\x18ok");
    }
}
