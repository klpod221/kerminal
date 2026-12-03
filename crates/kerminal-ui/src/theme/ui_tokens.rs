// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact UI color tokens matching `src/vue/assets/css/main.css`, `AboutModal.vue`, `Modal.vue`,
//! `Button.vue`, and `useFormStyles.ts`.

pub const BG_PRIMARY: u32 = 0x0d0d0d;
pub const BG_SECONDARY: u32 = 0x171717;
pub const BG_TERTIARY: u32 = 0x1a1a1a;
#[allow(dead_code)]
pub const BG_QUATERNARY: u32 = 0x0a0a0a;

pub const BORDER_GRAY_800: u32 = 0x222226;
pub const BORDER_GRAY_700: u32 = 0x2c2c32;
pub const SURFACE_HOVER: u32 = 0x262626;
pub const GHOST_HOVER: u32 = 0x37415166;

pub const BG_INPUT: u32 = 0x1f2937;
pub const BORDER_INPUT: u32 = 0x323238;
pub const BORDER_INPUT_HOVER: u32 = 0x45454e;
pub const BORDER_FOCUS_RGBA: u32 = 0x3b82f688;
pub const BORDER_ACCENT_HOVER_RGBA: u32 = 0x74c7ec55;
pub const BORDER_ACCENT_ACTIVE_RGBA: u32 = 0x74c7ec88;

pub const ZINC_800: u32 = 0x27272a;
pub const ZINC_800_40: u32 = 0x27272a66;
pub const ZINC_800_70: u32 = 0x27272ab3;
pub const ZINC_700_60: u32 = 0x3f3f4655;
pub const ZINC_700_40: u32 = 0x3f3f4638;
pub const ZINC_400: u32 = 0xa1a1aa;
pub const ZINC_200: u32 = 0xe4e4e7;

pub const ACCENT_BLUE: u32 = 0x74c7ec;
pub const BLUE_500_20: u32 = 0x3b82f633;
pub const BLUE_500_40: u32 = 0x3b82f666;
pub const BLUE_400: u32 = 0x60a5fa;

pub const GRADIENT_CYAN: u32 = 0x0891b2;
pub const GRADIENT_PURPLE: u32 = 0x9333ea;
pub const GRADIENT_CYAN_HOVER: u32 = 0x06b6d4;
pub const GRADIENT_PURPLE_HOVER: u32 = 0xa855f7;

pub const BTN_SECONDARY: u32 = 0x4b5563;
pub const BTN_SECONDARY_HOVER: u32 = 0x374151;
pub const BTN_DANGER: u32 = 0xdc2626;
pub const BTN_DANGER_HOVER: u32 = 0xb91c1c;

pub const PINK_BG: u32 = 0xec48991a;
pub const PINK_BG_HOVER: u32 = 0xec489933;
pub const PINK_BORDER: u32 = 0xec48994d;
pub const PINK_BORDER_HOVER: u32 = 0xec489999;
pub const PINK_TEXT: u32 = 0xf472b6;

pub const AMBER_BG: u32 = 0xf59e0b1a;
pub const AMBER_BG_HOVER: u32 = 0xf59e0b33;
pub const AMBER_BORDER: u32 = 0xf59e0b4d;
pub const AMBER_BORDER_HOVER: u32 = 0xf59e0b99;
pub const AMBER_TEXT: u32 = 0xfbbf24;

pub const ROSE_TEXT: u32 = 0xfb7185;

pub const TEXT_PRIMARY: u32 = 0xffffff;
pub const TEXT_SECONDARY: u32 = 0xd1d5db;
pub const TEXT_MUTED: u32 = 0x9ca3af;
pub const TEXT_DIM: u32 = 0x6b7280;

// Semantic status & overlay tokens
#[allow(dead_code)]
pub const DANGER_BG: u32 = 0xef444418;
#[allow(dead_code)]
pub const DANGER_BG_HOVER: u32 = 0xef444428;
#[allow(dead_code)]
pub const DANGER_BG_STRONG: u32 = 0xef444433;
#[allow(dead_code)]
pub const DANGER_BORDER: u32 = 0xef444455;
#[allow(dead_code)]
pub const DANGER_TEXT: u32 = 0xfca5a5;
#[allow(dead_code)]
pub const DANGER_ICON: u32 = 0xf87171;
#[allow(dead_code)]
pub const DANGER_SOLID: u32 = 0xef4444;

#[allow(dead_code)]
pub const SUCCESS_BG: u32 = 0x22c55e33;
#[allow(dead_code)]
pub const SUCCESS_BORDER: u32 = 0x15803d80;
#[allow(dead_code)]
pub const SUCCESS_TEXT: u32 = 0x34d399;
#[allow(dead_code)]
pub const SUCCESS_BRIGHT: u32 = 0x4ade80;
#[allow(dead_code)]
pub const SUCCESS_DOT: u32 = 0x22c55e;

#[allow(dead_code)]
pub const WARNING_BG: u32 = 0xeab30833;
#[allow(dead_code)]
pub const WARNING_BORDER: u32 = 0xa1620780;
#[allow(dead_code)]
pub const WARNING_TEXT: u32 = 0xfacc15;
#[allow(dead_code)]
pub const BROADCAST_BADGE_BG: u32 = 0x451a03cc;

#[allow(dead_code)]
pub const INFO_BORDER: u32 = 0x1d4ed880;
#[allow(dead_code)]
pub const TAB_ACTIVE_INDICATOR: u32 = 0x3b82f6;
#[allow(dead_code)]
pub const SPLITTER_HOVER: u32 = 0x4b5563;
#[allow(dead_code)]
pub const DROP_ZONE_BG: u32 = 0x3b82f61c;
#[allow(dead_code)]
pub const DROP_ZONE_PILL_BG: u32 = 0x111827eb;
#[allow(dead_code)]
pub const GHOST_BG: u32 = 0x171717f0;
#[allow(dead_code)]
pub const OVERLAY_BACKDROP: u32 = 0x00000080;
