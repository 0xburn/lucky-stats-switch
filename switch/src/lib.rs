//! Skyline plugin for Super Smash Bros. Ultimate: sends the matches smush_info saves to Lucky Stats over HTTPS, once somebody has entered the code it
//! shows on luckystats.gg/switch. It hooks nothing. All it asks the game is whether a match is on, so that the code never covers one, and the system which
//! buttons are held, for the ones that ask for a tournament's code; what it sends are
//! files that are on the SD card.
use courier_core::{
    cloud::{self, Cloud, Secure, Step},
    Net,
};
use skyline::libc::{
    c_void, close, connect, in_addr, recv, send, setsockopt, sockaddr, sockaddr_in, socket, AF_INET, SOCK_STREAM, SOL_SOCKET,
};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering::*},
    thread,
    time::Duration,
};

const HOME: &str = "sd:/ultimate/lucky_courier";
const REPLAYS: &str = "sd:/ultimate/smush_info/replays";
const SO_SNDTIMEO: i32 = 0x1005;
const SO_RCVTIMEO: i32 = 0x1006;
const TIMEOUT_SECONDS: i64 = 10;

#[repr(C)]
struct HostEnt {
    name: *const u8,
    aliases: *const *const u8,
    kind: i32,
    length: i32,
    addresses: *const *const u8,
}
#[repr(C)]
struct TimeVal {
    seconds: i64,
    micros: i64,
}

struct Console {
    by_name: Option<extern "C" fn(*const u8) -> *const HostEnt>,
}

impl Console {
    /// The game's own resolver, which Atmosphère's hosts file answers. Looked up by name, so that a missing one cannot stop the game from starting.
    fn new() -> Console {
        let mut at = 0usize;
        let found = unsafe { nnsdk::ro::LookupSymbol(&mut at, b"_ZN2nn6socket13GetHostByNameEPKc\0".as_ptr()) } == 0 && at != 0;
        Console { by_name: found.then(|| unsafe { std::mem::transmute(at) }) }
    }
}

struct Socket(i32);
impl Read for Socket {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let n = unsafe { recv(self.0, out.as_mut_ptr() as *mut _, out.len(), 0) };
        if n < 0 {
            Err(io::Error::new(io::ErrorKind::ConnectionReset, "the connection broke"))
        } else {
            Ok(n as usize)
        }
    }
}
impl Write for Socket {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let n = unsafe { send(self.0, data.as_ptr() as *const _, data.len(), 0) };
        if n <= 0 {
            Err(io::Error::new(io::ErrorKind::ConnectionReset, "the connection broke while sending"))
        } else {
            Ok(n as usize)
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
/// The game's `close` is for files and leaves a socket open: a console has only so many.
impl Drop for Socket {
    fn drop(&mut self) {
        match symbol("_ZN2nn6socket5CloseEi") {
            Some(at) => {
                unsafe { std::mem::transmute::<usize, extern "C" fn(i32) -> i32>(at)(self.0) };
            }
            None => {
                unsafe { close(self.0) };
            }
        }
    }
}

impl Console {
    fn connect_to(&mut self, host: &str, port: u16) -> Result<Socket, String> {
        let ip = numbers(host).or_else(|| self.lookup(host)).ok_or_else(|| format!("{host} has no address"))?;
        unsafe {
            let s = Socket(socket(AF_INET, SOCK_STREAM, 0));
            if s.0 < 0 {
                return Err("no socket: is the console online?".into());
            }
            let wait = TimeVal { seconds: TIMEOUT_SECONDS, micros: 0 };
            // (emulators read the first four bytes as milliseconds: 10 ms, too short, so they get a second try in their own form)
            let millis = (TIMEOUT_SECONDS * 1000) as u32;
            for option in [SO_SNDTIMEO, SO_RCVTIMEO] {
                setsockopt(s.0, SOL_SOCKET, option, &wait as *const _ as *const c_void, 16);
                setsockopt(s.0, SOL_SOCKET, option, &millis as *const _ as *const c_void, 4);
            }
            let to = sockaddr_in {
                sin_len: 16,
                sin_family: AF_INET as _,
                sin_port: port.to_be(),
                sin_addr: in_addr { s_addr: u32::from_ne_bytes(ip) },
                sin_zero: [0; 8],
            };
            if connect(s.0, &to as *const sockaddr_in as *const sockaddr, 16) < 0 {
                return Err(format!("cannot reach {host}:{port}"));
            }
            Ok(s)
        }
    }
}

impl Net for Console {
    fn lookup(&mut self, name: &str) -> Option<[u8; 4]> {
        let text = format!("{name}\0");
        unsafe {
            let entry = self.by_name?(text.as_ptr()).as_ref()?;
            if entry.length != 4 || entry.addresses.is_null() {
                return None;
            }
            let first = *entry.addresses;
            if first.is_null() {
                None
            } else {
                Some(*(first as *const [u8; 4]))
            }
        }
    }
}

/// A function of the game's or its SDK's, by its name, so that one this version lacks is only missing and not a crash.
fn symbol(name: &str) -> Option<usize> {
    let mut at = 0usize;
    (unsafe { nnsdk::ro::LookupSymbol(&mut at, format!("{name}\0").as_ptr()) } == 0 && at != 0).then_some(at)
}

/// The console's own generator for keys. The one the standard library uses here is not made for them, so without this there is no TLS and no key.
fn secret(out: &mut [u8]) -> bool {
    let Some(at) = symbol("_ZN2nn6crypto36GenerateCryptographicallyRandomBytesEPvm") else { return false };
    let fill: extern "C" fn(*mut u8, usize) = unsafe { std::mem::transmute(at) };
    fill(out.as_mut_ptr(), out.len());
    out.len() < 16 || out.iter().any(|b| *b != 0)
}
fn entropy(out: &mut [u8]) -> Result<(), getrandom::Error> {
    if secret(out) {
        Ok(())
    } else {
        Err(getrandom::Error::UNSUPPORTED)
    }
}
getrandom::register_custom_getrandom!(entropy);

impl Secure for Console {
    fn https(&mut self, host: &str, request: &[u8]) -> Result<Vec<u8>, String> {
        let mut s = courier_tls::secure(host, self.connect_to(host, 443)?)?;
        s.write_all(request).and_then(|_| s.flush()).map_err(|e| e.to_string())?;
        let (mut out, mut part) = (Vec::new(), [0u8; 1024]);
        while out.len() < 65536 && !courier_core::whole(&out) {
            match s.read(&mut part) {
                Ok(0) => break,
                Ok(n) => out.extend_from_slice(&part[..n]),
                Err(_) if !out.is_empty() => break,
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(out)
    }
    fn random(&mut self) -> Result<[u8; 32], String> {
        let mut out = [0; 32];
        if secret(&mut out) {
            Ok(out)
        } else {
            Err("this console gave no random numbers".into())
        }
    }
}

/// The console's own message box. (skyline::error::show_error gives it texts that are freed by then.)
fn message(short: &str, long: &str) {
    let (short, long) = (format!("{short}\0"), format!("{long}\0"));
    unsafe {
        let arg = nnsdk::err::ApplicationErrorArg::new_with_messages(
            1,
            short.as_ptr(),
            long.as_ptr(),
            &nnsdk::settings::LanguageCode_Make(nnsdk::settings::Language_Language_English),
        );
        nnsdk::err::ShowApplicationError(&arg);
    }
}

/// Whether a match is on: nothing may be put on the screen then.
fn fighting() -> bool {
    let (Some(ready), Some(instance)) = (
        symbol("_ZN3app8lua_bind32FighterManager__is_ready_go_implEPNS_14FighterManagerE"),
        symbol("_ZN3lib9SingletonIN3app14FighterManagerEE9instance_E"),
    ) else {
        return true;
    };
    let (ready, manager): (extern "C" fn(usize) -> bool, usize) = unsafe { (std::mem::transmute(ready), *(instance as *const usize)) };
    manager != 0 && ready(manager)
}

fn numbers(host: &str) -> Option<[u8; 4]> {
    let parts: Vec<u8> = host.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// What it is doing, for whoever looks at the SD card.
fn say(last: &mut String, now: String) {
    if *last == now {
        return;
    }
    println!("[lucky_courier] {now}");
    let _ = fs::write(format!("{HOME}/status.txt"), &now);
    *last = now;
}

/// Whether somebody has said whose matches these are.
static PAIRED: AtomicBool = AtomicBool::new(false);
/// Whether somebody asked, with the buttons, for the console to be lent to a tournament.
static LEND: AtomicBool = AtomicBool::new(false);
/// L, R and down on the D-pad, on any controller (ZL and ZR do as well: a GameCube controller has no others there).
const LEFT: u64 = 0x40 | 0x100;
const RIGHT: u64 = 0x80 | 0x200;
const DOWN: u64 = 0x8000;
fn asked(buttons: u64) -> bool {
    buttons & LEFT != 0 && buttons & RIGHT != 0 && buttons & DOWN != 0
}

/// Watches for those buttons, held for three seconds outside a match, once the console is connected. It only reads what the controllers say, by the system's own calls.
fn buttons() {
    let Some(style) = symbol("_ZN2nn3hid15GetNpadStyleSetERKj") else { return };
    let style: extern "C" fn(*const u32) -> u32 = unsafe { std::mem::transmute(style) };
    // By the kind of controller: a Pro one, the console's own, a pair of Joy-Cons, a GameCube one. What they answer begins alike: a counter, then the buttons.
    let kinds: Vec<(u32, extern "C" fn(*mut [u64; 16], *const u32))> = [
        (1, "_ZN2nn3hid12GetNpadStateEPNS0_16NpadFullKeyStateERKj"),
        (2, "_ZN2nn3hid12GetNpadStateEPNS0_17NpadHandheldStateERKj"),
        (4, "_ZN2nn3hid12GetNpadStateEPNS0_16NpadJoyDualStateERKj"),
        (32, "_ZN2nn3hid12GetNpadStateEPNS0_11NpadGcStateERKj"),
    ]
    .into_iter()
    .filter_map(|(flag, name)| {
        Some((flag, unsafe { std::mem::transmute::<usize, extern "C" fn(*mut [u64; 16], *const u32)>(symbol(name)?) }))
    })
    .collect();
    let mut held = 0;
    loop {
        thread::sleep(Duration::from_millis(100));
        if !PAIRED.load(Acquire) || fighting() {
            held = 0;
            continue;
        }
        let down = (0..8).chain([0x20]).any(|id: u32| {
            let has = style(&id);
            kinds.iter().any(|(flag, read)| {
                has & flag != 0 && {
                    let mut state = [0; 16];
                    read(&mut state, &id);
                    asked(state[1])
                }
            })
        });
        held = if down { held + 1 } else { 0 };
        if held == 30 {
            LEND.store(true, Release)
        }
    }
}

/// To the account of whoever enters the code. The code is put on the screen once each time the game starts, never in a match,
/// and is in status.txt as long as it lasts.
fn work() {
    // The SD card and the network come up while the game starts.
    thread::sleep(Duration::from_secs(20));
    let _ = fs::create_dir_all(HOME);
    let (mut last, mut net, mut troubles, mut shown) = (String::new(), Console::new(), 0, false);
    let mut cloud = Cloud::new(Path::new(HOME), Path::new(REPLAYS), cloud::SITE, true);
    let _ = thread::Builder::new().stack_size(0x10000).spawn(buttons);
    let mut lent = String::new();
    loop {
        if LEND.swap(false, AcqRel) {
            cloud.lend()
        }
        let step = cloud.step(&mut net);
        PAIRED.store(cloud.paired(), Release);
        troubles = if matches!(step, Step::Trouble(_)) { troubles + 1 } else { 0 };
        match &step {
            Step::Show(code) => {
                say(&mut last, format!("enter {code} at luckystats.gg/switch"));
                if !shown && !fighting() {
                    shown = true;
                    // (in a thread of its own: it stays until somebody closes it, and the code may be entered before that)
                    let (short, long) = (format!("Lucky Stats: enter {code} at luckystats.gg/switch"), format!("Enter this code at luckystats.gg/switch to send your matches to your account:\n\n{code}\n\nIt works for 15 minutes. A new one is shown the next time the game starts."));
                    let _ = thread::Builder::new().stack_size(0x10000).spawn(move || message(&short, &long));
                }
            }
            Step::Lend(code) => {
                say(&mut last, format!("for a tournament: enter {code} at luckystats.gg/switch"));
                if lent != *code && !fighting() {
                    lent = code.clone();
                    let (short, long) = (format!("Lucky Stats: tournament code {code}"), format!("The organizer enters this code at luckystats.gg/switch, under \"A tournament I run\":\n\n{code}\n\nUntil the tournament is over, matches go there and not to your own games. It works for 15 minutes."));
                    let _ = thread::Builder::new().stack_size(0x10000).spawn(move || message(&short, &long));
                }
            }
            Step::Lent(on) => say(&mut last, if *on { "at a tournament: matches go there" } else { "matches go to your own games" }.into()),
            Step::Paired => say(&mut last, "connected to Lucky Stats".into()),
            Step::Idle => {}
            Step::Sent(n) => {
                last.clear();
                say(&mut last, format!("sent {n}"))
            }
            Step::NotBlocked(why) => say(&mut last, format!("NOT SENDING. Nintendo is not blocked: {why}")),
            Step::Later(_) => say(&mut last, "Lucky Stats asked to wait".into()),
            Step::Trouble(why) => say(&mut last, format!("will try again: {why}")),
        }
        thread::sleep(Duration::from_secs(cloud::wait_after(&step, troubles)));
    }
}

#[skyline::main(name = "lucky_courier")]
pub fn main() {
    let _ = thread::Builder::new().stack_size(0x80000).spawn(work);
} // (TLS needs the room)
