// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Session recorder supporting Asciicast v2 (`.cast`) JSONL and stripped plain text (`.log`).

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingFormat {
    Asciicast,
    PlainText,
}

impl RecordingFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Asciicast => "cast",
            Self::PlainText => "log",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Asciicast => ".cast",
            Self::PlainText => ".log",
        }
    }
}

pub struct AsciicastRecorder {
    path: PathBuf,
    format: RecordingFormat,
    writer: BufWriter<File>,
    started_at: Instant,
}

impl AsciicastRecorder {
    pub fn start(path: PathBuf, cols: u16, rows: u16) -> std::io::Result<Self> {
        Self::start_with_format(path, cols, rows, RecordingFormat::Asciicast)
    }

    pub fn start_with_format(
        path: PathBuf,
        cols: u16,
        rows: u16,
        format: RecordingFormat,
    ) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::create(&path)?;
        let mut writer = BufWriter::new(file);
        if format == RecordingFormat::Asciicast {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            writeln!(
                writer,
                "{{\"version\":2,\"width\":{cols},\"height\":{rows},\"timestamp\":{ts}}}"
            )?;
            writer.flush()?;
        }

        Ok(Self {
            path,
            format,
            writer,
            started_at: Instant::now(),
        })
    }

    pub fn format(&self) -> RecordingFormat {
        self.format
    }

    pub fn record_output(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let text = String::from_utf8_lossy(bytes);
        match self.format {
            RecordingFormat::Asciicast => {
                let elapsed = self.started_at.elapsed().as_secs_f64();
                let escaped = json_escape(&text);
                let _ = writeln!(self.writer, "[{elapsed:.6},\"o\",\"{escaped}\"]");
            }
            RecordingFormat::PlainText => {
                let plain = strip_ansi_escapes(&text);
                let _ = write!(self.writer, "{plain}");
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn finish(mut self) -> PathBuf {
        let _ = self.writer.flush();
        self.path
    }
}

/// Strips CSI (`ESC [ ... final`), OSC (`ESC ] ... BEL|ST`), and 2-byte `ESC x` sequences
/// so `.log` recordings contain readable plain text.
pub fn strip_ansi_escapes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    let mut prev_esc = false;
                    for c in chars.by_ref() {
                        if c == '\x07' || (prev_esc && c == '\\') {
                            break;
                        }
                        prev_esc = c == '\x1b';
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if ch != '\r' {
            out.push(ch);
        }
    }
    out
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_valid_asciicast_v2_header_and_output_events() {
        let tmp = std::env::temp_dir().join(format!(
            "kerminal_cast_test_{}.cast",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut rec = AsciicastRecorder::start(tmp.clone(), 120, 40).unwrap();
        rec.record_output(b"hello \"world\"\r\n\x1b[32mok\x1b[0m");
        let finished = rec.finish();

        let content = fs::read_to_string(&finished).unwrap();
        let _ = fs::remove_file(&finished);
        let mut lines = content.lines();
        let header = lines.next().unwrap();
        assert!(header.contains("\"version\":2"));
        assert!(header.contains("\"width\":120"));
        assert!(header.contains("\"height\":40"));

        let event = lines.next().unwrap();
        assert!(event.contains(",\"o\",\"hello \\\"world\\\"\\r\\n\\u001b[32mok\\u001b[0m\"]"));
    }

    #[test]
    fn plain_text_recording_strips_ansi_and_osc_sequences() {
        let tmp = std::env::temp_dir().join(format!(
            "kerminal_log_test_{}.log",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut rec =
            AsciicastRecorder::start_with_format(tmp.clone(), 80, 24, RecordingFormat::PlainText)
                .unwrap();
        rec.record_output(b"\x1b]0;title\x07\x1b[31merror\x1b[0m: failed\r\n");
        let finished = rec.finish();

        let content = fs::read_to_string(&finished).unwrap();
        let _ = fs::remove_file(&finished);
        assert_eq!(content, "error: failed\n");
    }
}
