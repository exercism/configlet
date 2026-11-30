//! `configlet uuid`: output new version 4 UUIDs.

use crate::error::{Error, Result};
use crate::log;
use std::io::Write;

/// Returns a version 4 UUID, using the system's secure random number generator.
pub fn new_uuid() -> Result<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b)
        .map_err(|_| Error::Message("uuid: error: failed to read from the system CSPRNG".into()))?;
    b[6] = (b[6] & 0x0f) | 0x40; // Set the version to 4.
    b[8] = (b[8] & 0x3f) | 0x80; // Set the variant to 1.
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// Writes `n` UUIDs to stdout, up to a maximum of 1000.
pub fn uuid(n: u64) -> Result {
    const MAX: u64 = 1000;
    if n > MAX {
        log::normal(format!(
            "The UUID output limit is {MAX}, but {n} UUIDs were requested."
        ));
        log::normal(format!("Outputting {MAX} UUIDs:"));
    }
    let output = (0..n.min(MAX))
        .map(|_| new_uuid().map(|u| u + "\n"))
        .collect::<Result<String>>()?;
    let _ = std::io::stdout().write_all(output.as_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint::checks::is_uuid_v4;
    use std::collections::HashSet;

    #[test]
    fn uuids_are_valid_and_distinct() {
        let uuids: HashSet<String> = (0..1000).map(|_| new_uuid().unwrap()).collect();
        assert_eq!(uuids.len(), 1000);
        assert!(uuids.iter().all(|u| is_uuid_v4(u)));
    }
}
