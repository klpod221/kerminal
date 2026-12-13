// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lightweight OSC 133 shell integration tracker for prompt jumping and Copy Last Output.

use std::collections::VecDeque;

const MAX_BLOCKS: usize = 500;
const MAX_PAYLOAD: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Osc133Marker {
    PromptStart,
    CommandStart,
    OutputStart,
    CommandEnd(Option<i32>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandBlock {
    pub prompt_abs_line: usize,
    pub output_start_abs_line: Option<usize>,
    pub output_end_abs_line: Option<usize>,
    pub exit_code: Option<i32>,
}

#[derive(Clone, Copy, Default)]
enum ScanState {
    #[default]
    Ground,
    Esc,
    Osc,
    OscEsc,
}

#[derive(Default)]
pub struct ShellIntegrationTracker {
    state: ScanState,
    buf: Vec<u8>,
    blocks: VecDeque<CommandBlock>,
}

impl ShellIntegrationTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Scans incoming terminal bytes for OSC 133 markers (`ESC ] 133 ; <A|B|C|D> [;code] BEL|ST`).
    pub fn scan_and_record(&mut self, bytes: &[u8], abs_line: usize) {
        if matches!(self.state, ScanState::Ground) && !bytes.contains(&0x1b) {
            return;
        }
        let mut markers = Vec::new();
        for b in bytes.iter().copied() {
            match self.state {
                ScanState::Ground => {
                    if b == 0x1b {
                        self.state = ScanState::Esc;
                    }
                }
                ScanState::Esc => {
                    if b == b']' {
                        self.buf.clear();
                        self.state = ScanState::Osc;
                    } else if b != 0x1b {
                        self.state = ScanState::Ground;
                    }
                }
                ScanState::Osc => match b {
                    0x07 => {
                        if let Some(m) = parse_osc_133(&self.buf) {
                            markers.push(m);
                        }
                        self.buf.clear();
                        self.state = ScanState::Ground;
                    }
                    0x1b => self.state = ScanState::OscEsc,
                    _ if self.buf.len() < MAX_PAYLOAD => self.buf.push(b),
                    _ => {
                        self.buf.clear();
                        self.state = ScanState::Ground;
                    }
                },
                ScanState::OscEsc => {
                    if b == b'\\' {
                        if let Some(m) = parse_osc_133(&self.buf) {
                            markers.push(m);
                        }
                    }
                    self.buf.clear();
                    self.state = if b == 0x1b {
                        ScanState::Esc
                    } else {
                        ScanState::Ground
                    };
                }
            }
        }

        for marker in markers {
            self.record_marker(marker, abs_line);
        }
    }

    pub fn record_marker(&mut self, marker: Osc133Marker, abs_line: usize) {
        match marker {
            Osc133Marker::PromptStart => {
                if self.blocks.len() >= MAX_BLOCKS {
                    self.blocks.pop_front();
                }
                self.blocks.push_back(CommandBlock {
                    prompt_abs_line: abs_line,
                    output_start_abs_line: None,
                    output_end_abs_line: None,
                    exit_code: None,
                });
            }
            Osc133Marker::CommandStart => {
                // Command line finished; prompt stays anchored on current block.
            }
            Osc133Marker::OutputStart => {
                if let Some(last) = self.blocks.back_mut() {
                    last.output_start_abs_line = Some(abs_line);
                }
            }
            Osc133Marker::CommandEnd(code) => {
                if let Some(last) = self.blocks.back_mut() {
                    last.output_end_abs_line = Some(abs_line);
                    last.exit_code = code;
                }
            }
        }
    }

    pub fn prev_prompt_line(&self, current_abs_line: usize) -> Option<usize> {
        self.blocks
            .iter()
            .rev()
            .map(|b| b.prompt_abs_line)
            .find(|&line| line < current_abs_line)
    }

    pub fn next_prompt_line(&self, current_abs_line: usize) -> Option<usize> {
        self.blocks
            .iter()
            .map(|b| b.prompt_abs_line)
            .find(|&line| line > current_abs_line)
    }

    pub fn last_output_range(&self) -> Option<(usize, usize)> {
        self.blocks.iter().rev().find_map(|b| {
            let start = b.output_start_abs_line?;
            let end = b.output_end_abs_line?;
            if end >= start {
                Some((start, end))
            } else {
                None
            }
        })
    }

    pub fn blocks(&self) -> &VecDeque<CommandBlock> {
        &self.blocks
    }
}

fn parse_osc_133(payload: &[u8]) -> Option<Osc133Marker> {
    let s = std::str::from_utf8(payload).ok()?;
    let rest = s.strip_prefix("133;")?;
    let mut parts = rest.split(';');
    let kind = parts.next()?;
    match kind {
        "A" => Some(Osc133Marker::PromptStart),
        "B" => Some(Osc133Marker::CommandStart),
        "C" => Some(Osc133Marker::OutputStart),
        "D" => {
            let code = parts.next().and_then(|c| c.parse::<i32>().ok());
            Some(Osc133Marker::CommandEnd(code))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_osc_133_markers_and_tracks_blocks() {
        let mut tracker = ShellIntegrationTracker::new();
        tracker.scan_and_record(b"\x1b]133;A\x07$ ls\x1b]133;B\x07", 10);
        tracker.scan_and_record(b"\x1b]133;C\x07file1\nfile2", 11);
        tracker.scan_and_record(b"\x1b]133;D;0\x1b\\", 13);
        tracker.scan_and_record(b"\x1b]133;A\x07$ ", 14);

        assert_eq!(tracker.blocks().len(), 2);
        assert_eq!(tracker.last_output_range(), Some((11, 13)));
        assert_eq!(tracker.prev_prompt_line(14), Some(10));
        assert_eq!(tracker.next_prompt_line(10), Some(14));
        assert_eq!(tracker.blocks()[0].exit_code, Some(0));
    }

    #[test]
    fn handles_split_osc_133_marker_across_chunks() {
        let mut tracker = ShellIntegrationTracker::new();
        tracker.scan_and_record(b"ok\x1b]13", 5);
        tracker.scan_and_record(b"3;A\x07", 5);
        assert_eq!(tracker.blocks().len(), 1);
        assert_eq!(tracker.blocks()[0].prompt_abs_line, 5);
    }
}
