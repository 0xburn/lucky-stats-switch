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
/// A tournament's key, beside the console's own.
const GUEST: &str = "key-tournament.txt";
/// How often it asks whether a guest's code was entered.
const ASK_LENDING: Duration = Duration::from_secs(5);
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
    /// The same, for the tournament a connected console is lent to.
    Lend(String),
    /// It is lent now, or its owner's again.
    Lent(bool),
    Paired,
    Idle,
    Sent(usize),
    NotBlocked(String),
    Trouble(String),
    /// The site asks for time: seconds.
    Later(u64),
}

/// `key` is the console's own. `guest` is a tournament's, for as long as that lasts: matches played meanwhile go there with it and never to its owner's games.
/// `lending`: a guest's key whose code nobody has entered yet, when it was asked for last, and whether it has a code at all. It is not kept on the card:
/// starting the game again takes it back.
pub struct Cloud {
    guest: Option<String>,
    lending: Option<(String, Instant, bool)>,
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
        let guest = fs::read_to_string(home.join(GUEST)).ok().map(|k| k.trim().to_string()).filter(|k| right_key(k));
        Cloud {
            guest,
            lending: None,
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

    /// With the key that what is asked is for.
    fn ask(&self, net: &mut dyn Secure, method: &str, path: &str, body: &[u8]) -> Result<(u16, String), String> {
        let key = self.guest.as_deref().filter(|_| path.contains("/ultimate/tournament/")).or(self.key.as_deref()).ok_or("no key")?;
        self.ask_as(key, net, method, path, body)
    }
    fn ask_as(&self, key: &str, net: &mut dyn Secure, method: &str, path: &str, body: &[u8]) -> Result<(u16, String), String> {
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

    /// A connected console is asked for by a tournament: it shows a second code, and goes on as before until somebody enters that. Not one that is at a tournament already.
    pub fn lend(&mut self) {
        if self.paired && !self.tournament() && self.lending.is_none() {
            self.lending = Some((String::new(), Instant::now(), false))
        }
    }
    fn lend_on(&mut self, net: &mut dyn Secure) -> Result<Step, String> {
        let Some((key, _, coded)) = self.lending.clone() else { return Ok(Step::Idle) };
        if key.is_empty() {
            let k = format!("l7u_{}", hex(&net.random()?));
            self.lending = Some((k, Instant::now(), false));
            return self.lend_on(net);
        }
        self.lending = Some((key.clone(), Instant::now(), true));
        let (code, answer) = self
            .ask_as(&key, net, if coded { "GET" } else { "POST" }, PAIR, b"")
            .inspect_err(|_| self.lending = Some((key.clone(), Instant::now(), coded)))?;
        match (code, said(&answer, "status")) {
            (200 | 201, Some("waiting")) => {
                Ok(said(&answer, "code").filter(|c| c.len() == 9).map_or(Step::Idle, |c| Step::Lend(c.to_string())))
            }
            (200, Some("paired")) if said(&answer, "mode") == Some("tournament") => {
                self.lending = None;
                let (file, part) = (self.home.join(GUEST), self.home.join("key-tournament.part"));
                let _ = fs::remove_file(&file);
                fs::write(&part, &key).and_then(|_| fs::rename(&part, &file)).map_err(|e| format!("the SD card cannot be written: {e}"))?;
                self.guest = Some(key);
                Ok(Step::Lent(true))
            }
            // (nobody entered it in its fifteen minutes, or it was entered for somebody's own games: the console is its owner's as before)
            _ => {
                self.lending = None;
                Ok(Step::Lent(false))
            }
        }
    }
    /// Whether the tournament it is lent to goes on. Without an answer it does.
    fn guest_on(&mut self, net: &mut dyn Secure) {
        let Some(key) = self.guest.clone() else { return };
        if let Ok((200, a)) = self.ask_as(&key, net, "GET", PAIR, b"") {
            if matches!(said(&a, "status"), Some("revoked" | "unknown")) {
                self.give_back()
            }
        }
    }
    fn give_back(&mut self) {
        self.guest = None;
        let _ = fs::remove_file(self.home.join(GUEST));
    }

    /// What is wrong with an answer, for all that is sent.
    fn refused(&mut self, code: u16) -> Step {
        match code {
            401 if self.guest.is_some() => {
                self.give_back();
                Step::Lent(false)
            }
            401 => {
                self.paired = false;
                Step::Trouble("Lucky Stats does not know this console any more".into())
            }
            429 => Step::Later(600),
            code => Step::Trouble(format!("Lucky Stats answered {code}")),
        }
    }

    pub fn paired(&self) -> bool {
        self.paired
    }
    /// Whether matches go to a tournament: the console's own key is for one, or it is lent to one.
    pub fn tournament(&self) -> bool {
        self.tournament || self.guest.is_some()
    }

    pub fn step(&mut self, net: &mut dyn Secure) -> Step {
        let ready = if self.paired { self.outbox.waiting() } else { Vec::new() };
        let ask = self.paired && self.asked.elapsed() >= ASK_MODE;
        let lend = self.paired && self.lending.as_ref().is_some_and(|(_, at, coded)| !coded || at.elapsed() >= ASK_LENDING);
        if self.paired && ready.is_empty() && !ask && !lend {
            return Step::Idle;
        }
        if self.require_block {
            if let Some(open) = open_door(net) {
                return Step::NotBlocked(open);
            }
        }
        if !self.paired {
            // (whether it is lent is known before the first match is played)
            let step = self.pair(net).unwrap_or_else(Step::Trouble);
            if step == Step::Paired {
                self.guest_on(net)
            }
            return step;
        }
        if lend {
            return self.lend_on(net).unwrap_or_else(Step::Trouble);
        }
        if ask {
            self.asked = Instant::now();
            if let Ok((200, answer)) = self.ask(net, "GET", PAIR, b"") {
                if said(&answer, "status") == Some("paired") {
                    self.tournament = said(&answer, "mode") == Some("tournament")
                }
            }
            if self.guest.is_some() {
                self.guest_on(net);
                if self.guest.is_none() {
                    return Step::Lent(false);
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
            match self.ask(net, "POST", if self.tournament() { TOURNAMENT_GAMES } else { GAMES }, &body) {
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
        Step::Paired | Step::Lent(_) => 1,
        Step::Show(_) | Step::Lend(_) | Step::Idle | Step::Sent(_) => 5,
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
        guests: Vec<String>,
        sent_as: Vec<String>,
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
            if line.contains("/ultimate/") {
                self.sent_as.push(format!("{} {}", &key[4..6], if line.contains("/tournament/") { "tournament" } else { "own" }))
            }
            let guest = self.guests.contains(&key);
            let (code, said) = if guest && !self.revoked.contains(&key) {
                if line.contains(PAIR) {
                    (200, "{\"status\":\"paired\",\"mode\":\"tournament\"}".to_string())
                } else {
                    (201, "{\"gameId\":\"1\"}".into())
                }
            } else if !self.answer.is_empty() {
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
    fn paired(d: &Path) -> (Cloud, Site) {
        let mut c = cloud(d);
        let mut s = Site::default();
        c.step(&mut s);
        s.active = s.waiting.take();
        assert_eq!(c.step(&mut s), Step::Paired);
        (c, s)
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

    #[test]
    fn a_connected_console_can_be_lent_to_a_tournament_and_comes_back() {
        let d = card("lent");
        let (mut c, mut s) = paired(&d);
        let own = s.active.clone().unwrap();
        let soon = |c: &mut Cloud| {
            if let Some(l) = c.lending.as_mut() {
                l.1 = Instant::now().checked_sub(ASK_LENDING).unwrap()
            }
        };
        assert_eq!(c.step(&mut s), Step::Idle);
        c.lend();
        assert_eq!(c.step(&mut s), Step::Lend("CDFG-HJKM".into()));
        assert!(!c.tournament());
        c.lend();
        assert_eq!(s.made, 2, "asked twice, one code");
        play(&d, "before", 60);
        c.step(&mut s);
        assert_eq!(c.step(&mut s), Step::Sent(1));
        assert_eq!(s.sent_as, ["01 own"], "it goes on as before meanwhile");
        s.guests.push(s.waiting.take().unwrap());
        soon(&mut c);
        assert_eq!(c.step(&mut s), Step::Lent(true));
        assert!(c.tournament());
        play(&d, "there", 70);
        c.step(&mut s);
        assert_eq!(c.step(&mut s), Step::Sent(1));
        assert_eq!(s.sent_as[1], "02 tournament");
        // After a restart it is still there, before anything is played.
        let mut c = cloud(&d);
        assert_eq!(c.step(&mut s), Step::Paired);
        assert!(c.tournament());
        c.lend();
        assert!(c.lending.is_none());
        // The tournament is over: the console finds out by itself, and its owner's key was never touched.
        s.revoked.push(s.guests[0].clone());
        c.asked = Instant::now().checked_sub(ASK_MODE).unwrap();
        assert_eq!(c.step(&mut s), Step::Lent(false));
        assert!(!c.tournament() && c.paired());
        assert!(!d.join("home").join(GUEST).exists());
        assert_eq!(fs::read_to_string(d.join("home/key.txt")).unwrap(), own);
        play(&d, "home", 80);
        c.step(&mut s);
        assert_eq!(c.step(&mut s), Step::Sent(1));
        assert_eq!(s.sent_as.last().unwrap(), "01 own");
        assert_eq!(s.active.as_ref(), Some(&own));
    }
    #[test]
    fn a_code_nobody_enters_changes_nothing() {
        let d = card("unlent");
        let (mut c, mut s) = paired(&d);
        c.lend();
        assert!(matches!(c.step(&mut s), Step::Lend(_)));
        s.waiting = None;
        c.lending.as_mut().unwrap().1 = Instant::now().checked_sub(ASK_LENDING).unwrap();
        assert_eq!(c.step(&mut s), Step::Lent(false));
        assert!(c.paired() && !c.tournament() && !d.join("home").join(GUEST).exists());
        assert_eq!(c.step(&mut s), Step::Idle);
        // Entered for somebody's own games, it is not theirs either.
        c.lend();
        assert!(matches!(c.step(&mut s), Step::Lend(_)));
        let own = s.active.replace(s.waiting.take().unwrap());
        c.lending.as_mut().unwrap().1 = Instant::now().checked_sub(ASK_LENDING).unwrap();
        assert_eq!(c.step(&mut s), Step::Lent(false));
        assert!(!c.tournament());
        s.active = own;
        assert_eq!(c.step(&mut s), Step::Idle);
        // A console that is not connected has its own code to show.
        let d = card("unpaired");
        let mut c = cloud(&d);
        let mut s = Site::default();
        c.lend();
        assert!(matches!(c.step(&mut s), Step::Show(_)));
        assert!(c.lending.is_none());
    }
}
