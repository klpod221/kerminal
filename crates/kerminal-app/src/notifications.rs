// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

//! Best-effort native OS desktop notifications (non-blocking).

pub fn send_os_notification(summary: impl Into<String>, body: impl Into<String>) {
    let summary = summary.into();
    let body = body.into();
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new()
            .appname("Kerminal")
            .summary(&summary)
            .body(&body)
            .show();
    });
}
