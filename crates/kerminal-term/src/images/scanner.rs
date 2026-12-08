// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use super::MAX_PAYLOAD_BYTES;

/// Chunk emitted by `ImageStreamScanner`.
pub enum StreamChunk<'a> {
    Text(&'a [u8]),
    Sixel(Vec<u8>),
    ITerm2(Vec<u8>),
    Kitty(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScanState {
    Normal,
    AfterEsc,
    /// `ESC P ...` waiting to determine if Sixel (`q` param) or other DCS.
    DcsHead,
    /// Active Sixel DCS payload until `ESC \` or `BEL`.
    DcsSixel,
    /// `ESC ] ...` waiting to determine if `1337;File=` or normal OSC.
    OscHead,
    /// Active iTerm2 inline image payload until `BEL` or `ESC \`.
    OscITerm2,
    /// `ESC _ ...` waiting to determine if Kitty (`G`) or other APC.
    ApcHead,
    /// Active Kitty APC payload until `ESC \`.
    ApcKitty,
}

/// Zero-overhead stream interceptor that splits Sixel, iTerm2, and Kitty image sequences
/// out of incoming PTY/SSH byte streams before `alacritty_terminal` parses them.
pub struct ImageStreamScanner {
    state: ScanState,
    buf: Vec<u8>,
    saw_esc_in_seq: bool,
}

impl Default for ImageStreamScanner {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageStreamScanner {
    pub fn new() -> Self {
        Self {
            state: ScanState::Normal,
            buf: Vec::new(),
            saw_esc_in_seq: false,
        }
    }

    #[inline]
    fn abort_sequence(&mut self) {
        self.buf.clear();
        self.saw_esc_in_seq = false;
        self.state = ScanState::Normal;
    }

    pub fn scan<F>(&mut self, data: &[u8], mut emit: F)
    where
        F: FnMut(StreamChunk<'_>),
    {
        if self.state == ScanState::Normal && !data.contains(&0x1b) {
            emit(StreamChunk::Text(data));
            return;
        }

        let mut text_start = 0usize;
        let mut i = 0usize;

        while i < data.len() {
            let b = data[i];
            match self.state {
                ScanState::Normal => {
                    if b == 0x1b {
                        if i > text_start {
                            emit(StreamChunk::Text(&data[text_start..i]));
                        }
                        self.state = ScanState::AfterEsc;
                    }
                    i += 1;
                }
                ScanState::AfterEsc => {
                    match b {
                        b'P' => {
                            self.buf.clear();
                            self.buf.push(0x1b);
                            self.buf.push(b'P');
                            self.state = ScanState::DcsHead;
                        }
                        b']' => {
                            self.buf.clear();
                            self.buf.push(0x1b);
                            self.buf.push(b']');
                            self.state = ScanState::OscHead;
                        }
                        b'_' => {
                            self.buf.clear();
                            self.buf.push(0x1b);
                            self.buf.push(b'_');
                            self.state = ScanState::ApcHead;
                        }
                        _ => {
                            let esc_pair = [0x1b, b];
                            emit(StreamChunk::Text(&esc_pair));
                            self.state = ScanState::Normal;
                            text_start = i + 1;
                        }
                    }
                    i += 1;
                }
                ScanState::DcsHead => {
                    if b == 0x18 || b == 0x1a {
                        self.abort_sequence();
                        text_start = i + 1;
                    } else {
                        self.buf.push(b);
                        if b == b'q' {
                            // Strip leading ESC P for decode_sixel
                            self.buf.drain(..2);
                            self.saw_esc_in_seq = false;
                            self.state = ScanState::DcsSixel;
                        } else if !(b.is_ascii_digit() || b == b';' || b == b'?')
                            || self.buf.len() > 64
                        {
                            let raw = std::mem::take(&mut self.buf);
                            emit(StreamChunk::Text(&raw));
                            self.state = ScanState::Normal;
                            text_start = i + 1;
                        }
                    }
                    i += 1;
                }
                ScanState::DcsSixel => {
                    if b == 0x18 || b == 0x1a {
                        self.abort_sequence();
                        text_start = i + 1;
                    } else if self.saw_esc_in_seq && b == b'\\' {
                        self.buf.push(b);
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::Sixel(payload));
                    } else if b == 0x07 {
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::Sixel(payload));
                    } else {
                        self.saw_esc_in_seq = b == 0x1b;
                        if self.buf.len() < MAX_PAYLOAD_BYTES {
                            self.buf.push(b);
                        }
                    }
                    i += 1;
                }
                ScanState::OscHead => {
                    if b == 0x18 || b == 0x1a {
                        self.abort_sequence();
                        text_start = i + 1;
                    } else {
                        self.buf.push(b);
                        let after_prefix = &self.buf[2..];
                        const PREFIX: &[u8] = b"1337;File=";
                        if after_prefix == PREFIX {
                            self.buf.drain(..2);
                            self.saw_esc_in_seq = false;
                            self.state = ScanState::OscITerm2;
                        } else if !PREFIX.starts_with(after_prefix) || b == 0x07 {
                            let raw = std::mem::take(&mut self.buf);
                            emit(StreamChunk::Text(&raw));
                            self.state = ScanState::Normal;
                            text_start = i + 1;
                        }
                    }
                    i += 1;
                }
                ScanState::OscITerm2 => {
                    if b == 0x18 || b == 0x1a {
                        self.abort_sequence();
                        text_start = i + 1;
                    } else if b == 0x07 {
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::ITerm2(payload));
                    } else if self.saw_esc_in_seq && b == b'\\' {
                        self.buf.pop(); // remove trailing ESC
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::ITerm2(payload));
                    } else {
                        self.saw_esc_in_seq = b == 0x1b;
                        if self.buf.len() < MAX_PAYLOAD_BYTES {
                            self.buf.push(b);
                        }
                    }
                    i += 1;
                }
                ScanState::ApcHead => {
                    if b == 0x18 || b == 0x1a {
                        self.abort_sequence();
                        text_start = i + 1;
                    } else {
                        self.buf.push(b);
                        if b == b'G' {
                            self.buf.drain(..2);
                            self.saw_esc_in_seq = false;
                            self.state = ScanState::ApcKitty;
                        } else {
                            let raw = std::mem::take(&mut self.buf);
                            emit(StreamChunk::Text(&raw));
                            self.state = ScanState::Normal;
                            text_start = i + 1;
                        }
                    }
                    i += 1;
                }
                ScanState::ApcKitty => {
                    if b == 0x18 || b == 0x1a {
                        self.abort_sequence();
                        text_start = i + 1;
                    } else if self.saw_esc_in_seq && b == b'\\' {
                        self.buf.pop(); // remove trailing ESC
                        let payload = std::mem::take(&mut self.buf);
                        self.saw_esc_in_seq = false;
                        self.state = ScanState::Normal;
                        text_start = i + 1;
                        emit(StreamChunk::Kitty(payload));
                    } else {
                        self.saw_esc_in_seq = b == 0x1b;
                        if self.buf.len() < MAX_PAYLOAD_BYTES {
                            self.buf.push(b);
                        }
                    }
                    i += 1;
                }
            }
        }

        if self.state == ScanState::Normal && text_start < data.len() {
            emit(StreamChunk::Text(&data[text_start..]));
        }
    }
}
