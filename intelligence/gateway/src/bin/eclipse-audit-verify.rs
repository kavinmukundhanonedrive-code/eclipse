//! Verify an eclipse audit log (JSONL) without mutating it.
//! Usage: eclipse-audit-verify <path>  — exit 0 if the chain is intact.

use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: eclipse-audit-verify <audit.jsonl>");
        return ExitCode::from(2);
    };
    match eclipse_gate::audit::AuditLog::load_jsonl(&path) {
        Ok(log) => {
            println!("OK {} entries", log.entries().len());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("FAIL: {e}");
            ExitCode::from(1)
        }
    }
}