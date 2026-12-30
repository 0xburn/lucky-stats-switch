//! Straight to Lucky Stats, with no computer in between: the console makes its own key, shows a code, and once somebody has entered that code on
//! luckystats.gg/switch it sends each finished match.
//! The key can only send matches. It is made here and kept on the SD card; the site keeps its hash, and turns it off when its owner says so.
use crate::{hex, open_door, status_of, Net, Outbox};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const APP: &str = "ultimate-switch";
pub const SITE: &str = "luckystats.gg";
const PAIR: &str = "/api/integrations/v1/pair";
const GAMES: &str = "/api/integrations/v1/ultimate/games";
/// In tournament mode, which its owner sets on the site, matches go to that tournament.
const TOURNAMENT_GAMES: &str = "/api/integrations/v1/ultimate/tournament/games";
/// How often the console asks which mode it is in.
const ASK_MODE: Duration = Duration::from_secs(60);
/// What the site takes at once. A match is tens of KB.
const MAX_GAME: usize = 4 * 1024 * 1024;

/// One HTTPS request, and everything that was answered. Whoever makes it has checked the site's certificate.
pub trait Secure: Net {
    fn https(&mut self, host: &str, request: &[u8]) -> Result<Vec<u8>, String>;
    fn random(&mut self) -> Result<[u8; 32], String>;
}

#[derive(Debug, PartialEq, Clone)]
pub enum Step {
    /// Somebody has to enter this code.
    Show(String),
    Paired,
    Idle,
    Sent(usize),
    NotBlocked(String),
    Trouble(String),
    /// The site asks for time: seconds.
    Later(u64),
}

pub struct Cloud {
    home: PathBuf,
    site: String,
    key: Option<String>,
    paired: bool,
    tournament: bool,
    asked: Instant,
    outbox: Outbox,
    require_block: bool,
}

/// `"name":"value"` in a small answer.
fn said<'a>(answer: &'a str, name: &str) -> Option<&'a str> {
    let rest = answer.split_once(&format!("\"{name}\""))?.1.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    rest.split_once('"').map(|(v, _)| v)
}
fn right_key(text: &str) -> bool {
    text.len() == 68 && text.starts_with("l7u_") && text[4..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Cloud {
    pub fn new(home: &Path, replays: &Path, site: &str, require_block: bool) -> Cloud {
        let key = fs::read_to_string(home.join("key.txt")).ok().map(|k| k.trim().to_string()).filter(|k| right_key(k));
        Cloud {
            key,
            paired: false,
            tournament: false,
            asked: Instant::now(),
            outbox: Outbox::new(replays, &home.join("sent-luckystats.txt"), &[".bin"]),
            home: home.into(),
            site: site.into(),
            require_block,
        }
    }

    fn ask(&self, net: &mut dyn Secure, method: &str, path: &str, body: &[u8]) -> Result<(u16, String), String> {
        let key = self.key.as_deref().ok_or("no key")?;
        let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {key}\r\nX-App-Id: {APP}\r\nUser-Agent: lucky-courier\r\nAccept: application/json\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", self.site, body.len()).into_bytes();
        request.extend_from_slice(body);
        let answer = net.https(&self.site, &request)?;
        Ok((status_of(&answer).ok_or("no answer from Lucky Stats")?, String::from_utf8_lossy(&answer).into_owned()))
    }

    /// A new key, on the card before anybody is asked to trust it.
    fn make_key(&mut self, net: &mut dyn Secure) -> Result<(), String> {
        let key = format!("l7u_{}", hex(&net.random()?));
        let (file, part) = (self.home.join("key.txt"), self.home.join("key.part"));
        fs::create_dir_all(&self.home).and_then(|_| fs::write(&part, &key)).map_err(|e| format!("the SD card cannot be written: {e}"))?;
        let _ = fs::remove_file(&file);
        fs::rename(&part, &file).map_err(|e| format!("the SD card cannot be written: {e}"))?;
        self.key = Some(key);
        Ok(())
    }

    /// How the key stands. A code is asked for when there is none.
    fn pair(&mut self, net: &mut dyn Secure) -> Result<Step, String> {
        if self.key.is_none() {
            self.make_key(net)?
        }
        let (mut code, mut answer) = self.ask(net, "GET", PAIR, b"")?;
        if code == 200 && said(&answer, "status") == Some("revoked") {
            self.make_key(net)?;
            answer.clear();
        }
        if code == 200 && matches!(said(&answer, "status"), None | Some("unknown")) {
            (code, answer) = self.ask(net, "POST", PAIR, b"")?;
        }
        match (code, said(&answer, "status")) {
            (200, Some("paired")) => {
                self.paired = true;
                self.asked = Instant::now();
                self.tournament = said(&answer, "mode") == Some("tournament");
                // The first time, what is on the card already stays there: only what is played from now on is sent.
                if !self.outbox.begun() {
                    self.outbox.skip_all()
                }
                Ok(Step::Paired)
            }
            (200 | 201, Some("waiting")) => said(&answer, "code")
                .filter(|c| c.len() == 9)
                .map(|c| Step::Show(c.to_string()))
                .ok_or_else(|| "Lucky Stats gave no code".into()),
            (429, _) => Ok(Step::Later(60)),
            (403, _) => Err("Lucky Stats is not taking Switches yet".into()),
            (code, _) => Err(format!("Lucky Stats answered {code}")),
        }
    }

    /// What is wrong with an answer, for all that is sent.
    fn refused(&mut self, code: u16) -> Step {
        match code {
            401 => {
                self.paired = false;
                Step::Trouble("Lucky Stats does not know this console any more".into())
            }
            429 => Step::Later(600),
            code => Step::Trouble(format!("Lucky Stats answered {code}")),
        }
    }

    pub fn step(&mut self, net: &mut dyn Secure) -> Step {
        let ready = if self.paired { self.outbox.waiting() } else { Vec::new() };
        let ask = self.paired && self.asked.elapsed() >= ASK_MODE;
        if self.paired && ready.is_empty() && !ask {
            return Step::Idle;
        }
        if self.require_block {
            if let Some(open) = open_door(net) {
                return Step::NotBlocked(open);
            }
        }
        if !self.paired {
            return self.pair(net).unwrap_or_else(Step::Trouble);
        }
        if ask {
            self.asked = Instant::now();
            if let Ok((200, answer)) = self.ask(net, "GET", PAIR, b"") {
                if said(&answer, "status") == Some("paired") {
                    self.tournament = said(&answer, "mode") == Some("tournament")
                }
            }
        }
        let mut sent = 0;
        for (stem, name) in ready {
            let id = format!("{stem}/{name}");
            let body = match self.outbox.read(&stem, &name) {
                Ok(b) => b,
                Err(e) => return Step::Trouble(format!("{id}: {e}")),
            };
            if body.len() > MAX_GAME {
                self.outbox.refuse(id);
                continue;
            }
            match self.ask(net, "POST", if self.tournament { TOURNAMENT_GAMES } else { GAMES }, &body) {
                Err(e) => return Step::Trouble(e),
                Ok((200..=299, _)) => {
                    self.outbox.remember(id);
                    sent += 1
                }
                Ok((400 | 413 | 422, _)) => self.outbox.refuse(id),
                Ok((code, _)) => return self.refused(code),
            }
        }
        if sent > 0 {
            Step::Sent(sent)
        } else {
            Step::Idle
        }
    }
}

/// How long until the next step, in seconds.
pub fn wait_after(step: &Step, troubles: u32) -> u64 {
    match step {
        Step::Paired => 1,
        Step::Show(_) | Step::Idle | Step::Sent(_) => 5,
        Step::NotBlocked(_) => 60,
        Step::Later(s) => *s,
        Step::Trouble(_) => (5u64 << troubles.min(6)).min(300),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The site, as far as a console sees it.
    #[derive(Default)]
    struct Site {
        tournament: bool,
        open: bool,
        active: Option<String>,
        waiting: Option<String>,
        revoked: Vec<String>,
        games: Vec<usize>,
        answer: Vec<u16>,
        asked: Vec<String>,
        made: u8,
    }
    impl Net for Site {
        fn lookup(&mut self, _: &str) -> Option<[u8; 4]> {
            Some(if self.open { [52, 1, 2, 3] } else { [127, 0, 0, 1] })
        }
    }
    impl Secure for Site {
        fn random(&mut self) -> Result<[u8; 32], String> {
            self.made += 1;
            Ok([self.made; 32])
        }
        fn https(&mut self, host: &str, request: &[u8]) -> Result<Vec<u8>, String> {
            assert_eq!(host, SITE);
            let at = request.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
            let head = String::from_utf8(request[..at].to_vec()).unwrap();
            let body = &request[at + 4..];
            let key = head.lines().find_map(|l| l.strip_prefix("Authorization: Bearer ")).unwrap().to_string();
            assert!(right_key(&key));
            let line = head.lines().next().unwrap().to_string();
            self.asked.push(line.clone());
            let (code, said) = if !self.answer.is_empty() {
                (self.answer.remove(0), String::new())
            } else if line.contains("/games ") {
                if self.active.as_ref() == Some(&key) {
                    self.games.push(body.len());
                    (201, "{\"gameId\":\"1\"}".into())
                } else {
                    (401, "{\"error\":\"invalid_credentials\"}".into())
                }
            } else if self.revoked.contains(&key) {
                (200, "{\"status\":\"revoked\"}".into())
            } else if self.active.as_ref() == Some(&key) {
                (200, format!("{{\"status\":\"paired\",\"mode\":\"{}\"}}", if self.tournament { "tournament" } else { "friendly" }))
            } else if self.waiting.as_ref() == Some(&key) {
                (200, "{\"status\":\"waiting\",\"code\":\"CDFG-HJKM\",\"expiresInSeconds\":800}".into())
            } else if line.starts_with("POST") {
                self.waiting = Some(key);
                (201, "{\"status\": \"waiting\", \"code\": \"CDFG-HJKM\"}".into())
            } else {
                (200, "{\"status\":\"unknown\"}".into())
            };
            Ok(format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\n\r\n{said}").into_bytes())
        }
    }
    fn card(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cloud-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("r/old")).unwrap();
        fs::write(d.join("r/old/replay1.bin"), b"before").unwrap();
        d
    }
    fn cloud(d: &Path) -> Cloud {
        Cloud::new(&d.join("home"), &d.join("r"), SITE, true)
    }
    fn play(d: &Path, name: &str, size: usize) {
        fs::create_dir_all(d.join("r").join(name)).unwrap();
        fs::write(d.join("r").join(name).join("replay2.bin"), vec![1; size]).unwrap();
        fs::write(d.join("r").join(name).join("a.log"), b"{}").unwrap();
    }

    #[test]
    fn a_new_console_shows_a_code_then_sends_what_is_played() {
        let d = card("new");
        let mut c = cloud(&d);
        let mut s = Site::default();
        assert_eq!(c.step(&mut s), Step::Show("CDFG-HJKM".into()));
        assert_eq!(c.step(&mut s), Step::Show("CDFG-HJKM".into()));
        s.active = s.waiting.take();
        assert_eq!(c.step(&mut s), Step::Paired);
        play(&d, "one", 70);
        assert_eq!(c.step(&mut s), Step::Idle); // (it may still be written)
        assert_eq!(c.step(&mut s), Step::Sent(1));
        assert_eq!(s.games, [70]); // not the results file, nor what was there before
                                   // After a restart: the same key, no code, nothing twice.
        let mut c = cloud(&d);
        assert_eq!(c.step(&mut s), Step::Paired);
        play(&d, "two", 80);
        c.step(&mut s);
        assert_eq!(c.step(&mut s), Step::Sent(1));
        assert_eq!(s.games, [70, 80]);
        assert_eq!(s.made, 1);
    }
    #[test]
    fn a_game_played_while_it_was_off_goes_after_a_restart() {
        let d = card("off");
        let mut c = cloud(&d);
        let mut s = Site::default();
        c.step(&mut s);
        s.active = s.waiting.take();
        c.step(&mut s);
        play(&d, "late", 50);
        let mut c = cloud(&d);
        assert_eq!(c.step(&mut s), Step::Paired);
        c.step(&mut s);
        assert_eq!(c.step(&mut s), Step::Sent(1));
    }
    #[test]
    fn nothing_goes_out_while_nintendo_is_reachable() {
        let d = card("open");
        let mut c = cloud(&d);
        let mut s = Site { open: true, ..Default::default() };
        assert!(matches!(c.step(&mut s), Step::NotBlocked(_)));
        assert!(s.asked.is_empty());
        assert_eq!(s.made, 0);
    }
    #[test]
    fn a_revoked_console_makes_a_new_key() {
        let d = card("revoked");
        let mut c = cloud(&d);
        let mut s = Site::default();
        c.step(&mut s);
        let key = s.waiting.take().unwrap();
        s.active = Some(key.clone());
        c.step(&mut s);
        s.active = None;
        s.revoked.push(key.clone());
        play(&d, "one", 60);
        c.step(&mut s);
        assert!(matches!(c.step(&mut s), Step::Trouble(_)));
        assert_eq!(c.step(&mut s), Step::Show("CDFG-HJKM".into()));
        assert_ne!(s.waiting.as_ref(), Some(&key));
        s.active = s.waiting.take();
        assert_eq!(c.step(&mut s), Step::Paired);
        assert_eq!(c.step(&mut s), Step::Sent(1)); // and what waited is not lost
    }
    #[test]
    fn it_waits_when_told_to_and_keeps_what_did_not_arrive() {
        let d = card("busy");
        let mut c = cloud(&d);
        let mut s = Site::default();
        c.step(&mut s);
        s.active = s.waiting.take();
        c.step(&mut s);
        play(&d, "one", 60);
        c.step(&mut s);
        s.answer = vec![429, 503];
        assert_eq!(c.step(&mut s), Step::Later(600));
        assert!(matches!(c.step(&mut s), Step::Trouble(_)));
        assert_eq!(c.step(&mut s), Step::Sent(1));
    }
    #[test]
    fn a_damaged_key_file_is_replaced() {
        let d = card("bad");
        fs::create_dir_all(d.join("home")).unwrap();
        fs::write(d.join("home/key.txt"), "l7u_zz\r\nX: y").unwrap();
        let mut c = cloud(&d);
        let mut s = Site::default();
        assert!(matches!(c.step(&mut s), Step::Show(_)));
        assert!(right_key(&fs::read_to_string(d.join("home/key.txt")).unwrap()));
    }
    #[test]
    fn a_tournament_has_its_own_way() {
        let d = card("mode");
        let mut c = cloud(&d);
        let mut s = Site { tournament: true, ..Default::default() };
        c.step(&mut s);
        s.active = s.waiting.take();
        assert_eq!(c.step(&mut s), Step::Paired);
        play(&d, "one", 70);
        c.step(&mut s);
        assert_eq!(c.step(&mut s), Step::Sent(1));
        assert!(s.asked.last().unwrap().contains(TOURNAMENT_GAMES));
        s.tournament = false;
        c.asked = Instant::now().checked_sub(ASK_MODE).unwrap();
        c.step(&mut s);
        play(&d, "two", 70);
        c.step(&mut s);
        assert_eq!(c.step(&mut s), Step::Sent(1));
        assert!(s.asked.last().unwrap().contains(GAMES));
    }
}
