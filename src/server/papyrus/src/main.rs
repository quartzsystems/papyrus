// Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
// licensed under the terms of the MIT license which can be found in the
// root directory of this project.

//! The `papyrus` binary.

use clap::Parser;

#[derive(Debug, Parser)]
#[command(name = "papyrus", version = release::LONG_VERSION, about = "Self-hosted IT documentation platform")]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
