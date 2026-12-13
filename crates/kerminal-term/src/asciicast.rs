// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Asciicast v2 (`.cast`) session recorder writing streaming JSONL events.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub struct AsciicastRecorder {
    path: PathBuf,
    writer: BufWriter<File>,
    started_at: Instant,
}

impl AsciicastRecorder {
    pub fn start(path: PathBuf, cols: u16, rows: u16) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = File::create(&path)?;
        let mut writer = BufWriter::new(file);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        writeln!(
            writer,
            "{{\"version\":2,\"width\":{cols},\"height\":{rows},\"timestamp\":{ts}}}"
        )?;
        writer.flush()?;

        Ok(Self {
            path,
            writer,
            started_at: Instant::now(),
        })
    }

    pub fn record_output(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let elapsed = self.started_at.elapsed().as_secs_f64();
        let text = String::from_utf8_lossy(bytes);
        let escaped = json_escape(&text);
        let _ = writeln!(self.writer, "[{elapsed:.6},\"o\",\"{escaped}\"]");
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn finish(mut self) -> PathBuf {
        let _ = self.writer.flush();
        self.path
    }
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
}
