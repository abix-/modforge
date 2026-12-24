//! Every field and method of every SCRAPSCRAP class.
//!
//! Read-only. One shim call (`Il2CppBridge.AssemblyMembers`) reads
//! `BAP.SCRAP` and `Assembly-CSharp`'s classes from the runtime: parent,
//! fields with type and offset, methods with return and parameter types.
//!
//! Set `SCRAP_FILTER=<substring>` (case-insensitive) to print only matching
//! classes; unset prints everything.
//!
//! ```text
//! k3sc cargo-lock test -p scrapscrap-mod --test research_members -- --test-threads=1 --nocapture
//! ```
//!
//! SKIPs (prints why and passes) when the game is not running.

use crate::common;
use common::{api, ping_or_skip};
use unityforge::client::assembly_members;

const ASSEMBLIES: &[&str] = &["BAP.SCRAP", "Assembly-CSharp"];

#[test]
fn game_members() {
    let api = api();
    if ping_or_skip(&api).is_none() {
        return;
    }

    let filter = std::env::var("SCRAP_FILTER")
        .ok()
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    for &assembly in ASSEMBLIES {
        let start = std::time::Instant::now();
        let Some(text) = assembly_members(&api, assembly) else {
            continue;
        };
        let took = start.elapsed();

        match &filter {
            Some(needle) => {
                let mut emit = false;
                let mut matched_classes = 0usize;
                for line in text.lines() {
                    if line.starts_with("class ") {
                        emit = line.to_ascii_lowercase().contains(needle);
                        if emit {
                            matched_classes += 1;
                        }
                    }
                    if emit {
                        println!("{line}");
                    }
                }
                println!(
                    "=== {assembly}: {matched_classes} classes matched filter '{needle}', read in {took:?}"
                );
            }
            None => {
                print!("{text}");
            }
        }

        let count = |prefix: &str| {
            text.lines()
                .filter(|l| l.trim_start().starts_with(prefix))
                .count()
        };
        println!(
            "=== {assembly}: {} classes, {} fields, {} methods, read in {took:?}",
            count("class "),
            count("field "),
            count("method ")
        );
    }
}
