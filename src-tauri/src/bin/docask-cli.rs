//! `docask-cli.exe` — the console companion for DocAsk. A thin wrapper; all the logic lives in
//! `docask_lib::cli` so it can be unit-tested. No `windows_subsystem = "windows"` here: this must
//! stay a console app so another program can read its stdout.

fn main() {
    std::process::exit(docask_lib::cli::main());
}
