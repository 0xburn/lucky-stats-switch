//! What is on the SD card and not sent yet, and the check that Nintendo is blocked.
//! What differs between a Switch and a computer (sockets, name lookups) is behind `Net`, so this is tested on a computer.
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub mod cloud;

pub const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_REFUSALS: u32 = 5;

pub trait Net {
    /// Where a name leads: None when it has no address.
    fn lookup(&mut self, name: &str) -> Option<[u8; 4]>;
}

/// Names that go into a path or a header as they are.
pub fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn status_of(answer: &[u8]) -> Option<u16> {
    let line = answer.split(|b| *b == b'\r').next()?;
    let line = std::str::from_utf8(line).ok()?;
    line.strip_prefix("HTTP/1.")?.split(' ').nth(1)?.parse().ok()
}

/// Whether an answer is all there. Not every server, nor every console's sockets, closes the connection at once when it is.
pub fn whole(answer: &[u8]) -> bool {
    let Some(at) = answer.windows(4).position(|w| w == b"\r\n\r\n") else { return false };
    let (head, body) = (String::from_utf8_lossy(&answer[..at]).to_ascii_lowercase(), &answer[at + 4..]);
    let field =
        |name: &str| head.lines().find_map(|l| l.strip_prefix(name).and_then(|v| v.strip_prefix(':')).map(|v| v.trim().to_string()));
    if field("transfer-encoding").as_deref() == Some("chunked") {
        return body == b"0\r\n\r\n" || body.ends_with(b"\r\n0\r\n\r\n");
    }
    field("content-length").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| body.len() >= n)
}

/// Names a Switch uses to talk to Nintendo: accounts, sign-in, system updates, telemetry, the shop.
pub const NINTENDO: [&str; 5] = [
    "dauth-lp1.ndas.srv.nintendo.net",
    "aauth-lp1.ndas.srv.nintendo.net",
    "accounts.nintendo.com",
    "atumn.hac.lp1.d4c.nintendo.net",
    "receive-lp1.dg.srv.nintendo.net",
];

/// Why Nintendo may be reachable, or None when it is blocked. At least one name has to lead back to this console, which only a
/// hosts file does: names that merely fail to resolve would look the same with no block and a broken connection.
pub fn open_door(net: &mut dyn Net) -> Option<String> {
    let mut proven = false;
    for name in NINTENDO {
        match net.lookup(name) {
            Some(ip) if ip[0] == 127 || ip == [0, 0, 0, 0] => proven = true,
            Some(ip) => return Some(format!("{name} is {}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3])),
            None => {}
        }
    }
    (!proven).then(|| "no Nintendo name leads back to this console: the hosts file is not in use".to_string())
}

/// What smush_info has saved and is not sent yet.
pub struct Outbox {
    replays: PathBuf,
    ledger: PathBuf,
    sent: HashSet<String>,
    sizes: HashMap<String, u64>,
    refused: HashMap<String, u32>,
    kinds: &'static [&'static str],
}

impl Outbox {
    pub fn new(replays: &Path, ledger: &Path, kinds: &'static [&'static str]) -> Outbox {
        let sent = fs::read_to_string(ledger).unwrap_or_default().lines().map(str::to_string).collect();
        Outbox { replays: replays.into(), ledger: ledger.into(), sent, sizes: HashMap::new(), refused: HashMap::new(), kinds }
    }

    fn files(&self) -> Vec<(String, String, u64)> {
        let mut found = Vec::new();
        for dir in fs::read_dir(&self.replays).into_iter().flatten().flatten() {
            let Ok(stem) = dir.file_name().into_string() else { continue };
            if !safe_name(&stem) || !dir.path().is_dir() {
                continue;
            }
            for file in fs::read_dir(dir.path()).into_iter().flatten().flatten() {
                let Ok(name) = file.file_name().into_string() else { continue };
                if !safe_name(&name) || !self.kinds.iter().any(|k| name.ends_with(k)) || self.sent.contains(&format!("{stem}/{name}")) {
                    continue;
                }
                if let Ok(size) = fs::metadata(file.path()).map(|m| m.len()) {
                    found.push((stem.clone(), name, size))
                }
            }
        }
        found
    }

    /// Files not sent yet, oldest match first, whose size is what it was the last time (so nobody is still writing them).
    pub fn waiting(&mut self) -> Vec<(String, String)> {
        let mut ready = Vec::new();
        let mut seen = HashMap::new();
        for (stem, name, size) in self.files() {
            let id = format!("{stem}/{name}");
            if self.refused.get(&id).copied().unwrap_or(0) >= MAX_REFUSALS || size == 0 || size > MAX_FILE {
                continue;
            }
            if self.sizes.get(&id) == Some(&size) {
                ready.push((stem, name))
            }
            seen.insert(id, size);
        }
        self.sizes = seen;
        ready.sort();
        ready
    }

    pub fn read(&self, stem: &str, name: &str) -> std::io::Result<Vec<u8>> {
        fs::read(self.replays.join(stem).join(name))
    }

    pub fn remember(&mut self, id: String) {
        // If the card cannot be written the file goes again after a restart, which does no harm.
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&self.ledger) {
            let _ = writeln!(f, "{id}");
        }
        self.sent.insert(id);
    }

    pub fn refuse(&mut self, id: String) {
        *self.refused.entry(id).or_insert(0) += 1
    }

    /// Whether anything was ever noted.
    pub fn begun(&self) -> bool {
        self.ledger.exists()
    }

    /// Leaves what is there now where it is.
    pub fn skip_all(&mut self) {
        let _ = fs::OpenOptions::new().create(true).append(true).open(&self.ledger);
        for (stem, name, _) in self.files() {
            self.remember(format!("{stem}/{name}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_whole_when_it_says_so() {
        for (answer, right) in [
            ("HTTP/1.1 200 OK\r\nContent-Le", false),
            ("HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{", false),
            ("HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}", true),
            ("HTTP/1.1 204 X\r\nContent-Length: 0\r\n\r\n", true),
            ("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n", false),
            ("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n", true),
            ("HTTP/1.1 200 OK\r\n\r\n{}", false),
        ] {
            assert_eq!(whole(answer.as_bytes()), right, "{answer}");
        }
    }
    #[test]
    fn names() {
        assert!(!safe_name("../x") && !safe_name("a/b") && !safe_name(".hidden") && safe_name("match2026.bin"));
    }
}
