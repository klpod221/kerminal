// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=kerminal.rc");
        println!("cargo:rerun-if-changed=../../packaging/icons/kerminal.ico");
        embed_resource::compile("kerminal.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
