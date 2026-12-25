// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared compact control sizing scale (Ant Design–style) for buttons, inputs, selects, and badges.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlSize {
    Xs,
    Sm,
    #[default]
    Md,
    Lg,
    Xl,
}

impl ControlSize {
    pub const fn height_px(self) -> f32 {
        match self {
            Self::Xs => 22.0,
            Self::Sm => 26.0,
            Self::Md => 30.0,
            Self::Lg => 36.0,
            Self::Xl => 42.0,
        }
    }

    pub const fn padding_x_px(self) -> f32 {
        match self {
            Self::Xs => 8.0,
            Self::Sm => 10.0,
            Self::Md => 12.0,
            Self::Lg => 14.0,
            Self::Xl => 18.0,
        }
    }

    pub const fn font_size_px(self) -> f32 {
        match self {
            Self::Xs => 11.0,
            Self::Sm => 12.0,
            Self::Md => 13.0,
            Self::Lg => 14.0,
            Self::Xl => 15.0,
        }
    }

    pub const fn icon_size_px(self) -> f32 {
        match self {
            Self::Xs => 12.0,
            Self::Sm => 13.0,
            Self::Md => 14.0,
            Self::Lg => 15.0,
            Self::Xl => 16.0,
        }
    }

    pub const fn radius_px(self) -> f32 {
        match self {
            Self::Xs => 4.0,
            Self::Sm | Self::Md => 6.0,
            Self::Lg | Self::Xl => 8.0,
        }
    }

    pub const fn gap_px(self) -> f32 {
        match self {
            Self::Xs => 4.0,
            Self::Sm => 5.0,
            Self::Md => 6.0,
            Self::Lg | Self::Xl => 8.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ControlSize;

    #[test]
    fn control_size_scale_is_monotonic_and_compact() {
        let sizes = [
            ControlSize::Xs,
            ControlSize::Sm,
            ControlSize::Md,
            ControlSize::Lg,
            ControlSize::Xl,
        ];
        assert_eq!(ControlSize::Sm.height_px(), 26.0);
        assert_eq!(ControlSize::Md.height_px(), 30.0);
        assert_eq!(ControlSize::default(), ControlSize::Md);

        for pair in sizes.windows(2) {
            assert!(pair[0].height_px() < pair[1].height_px());
            assert!(pair[0].padding_x_px() < pair[1].padding_x_px());
            assert!(pair[0].font_size_px() < pair[1].font_size_px());
            assert!(pair[0].icon_size_px() < pair[1].icon_size_px());
            assert!(pair[0].radius_px() <= pair[1].radius_px());
            assert!(pair[0].gap_px() <= pair[1].gap_px());
        }
    }
}
