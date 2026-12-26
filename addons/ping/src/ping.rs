//! The servers, each pinged by a thread of its own, and what they answered.
use crate::shared;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{ICMP_ECHO_REPLY, ICMPV6_ECHO_REPLY_LH, Icmp6CreateFile, Icmp6SendEcho2, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho};
use windows::Win32::Networking::WinSock::{AF_INET6, SOCKADDR_IN6};

/// An answer that did not come within `TIMEOUT`.
pub const LOST: i32 = -1;
const TIMEOUT: u32 = 1000;
/// So many answers are kept of each server.
const KEPT: usize = 300;
/// So many servers there can be.
pub const MOST: usize = 8;
const FIRST: &str = "1.1.1.1\tCloudflare\t8.8.8.8\tGoogle\t9.9.9.9\tQuad9";
/// An emptied list was kept as this once; now one server always stays.
const NONE: &str = "-";
/// Before the address of a server that is switched off.
const OFF: char = '!';
const SETTING: &str = "Servers";

/// A line of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub host: String,
    pub name: String,
    pub on: bool,
}

pub struct Server {
    pub host: String,
    pub name: String,
    log: Mutex<VecDeque<i32>>,
    gone: AtomicBool,
}

impl Server {
    pub fn log(&self) -> Vec<i32> {
        lock(&self.log).iter().copied().collect()
    }

    fn take(&self, ms: i32) {
        let mut log = lock(&self.log);
        if log.len() >= KEPT {
            log.pop_front();
        }
        log.push_back(ms);
    }

    fn run(&self) {
        let mut found: Option<(IpAddr, Instant)> = None;
        while !self.gone.load(Ordering::Relaxed) {
            let began = Instant::now();
            // The name is looked up again after a loss, and now and then: it may have moved.
            if found.is_none_or(|f| f.1.elapsed().as_secs() >= 300) {
                found = address(&self.host).map(|a| (a, Instant::now()));
            }
            let ms = found.and_then(|f| echo(f.0)).map_or(LOST, |ms| ms.min(9999) as i32);
            if ms == LOST {
                found = None;
            }
            self.take(ms);
            // In short sleeps: it may be gone, or the user has chosen another pace.
            while !self.gone.load(Ordering::Relaxed) {
                let left = every().saturating_sub(began.elapsed());
                if left.is_zero() {
                    break;
                }
                std::thread::sleep(left.min(Duration::from_millis(500)));
            }
        }
    }
}

pub fn every() -> Duration {
    Duration::from_secs(shared::number("PingEvery", 1).clamp(1, 60).into())
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a server's ping is now. One lost answer is not an outage: the one before it counts.
pub fn now(log: &[i32]) -> Option<i32> {
    match log {
        [.., before, LOST] => Some(*before),
        _ => log.last().copied(),
    }
}

/// The slowest server's ping; lost when any does not answer.
pub fn worst(logs: &[Vec<i32>]) -> Option<i32> {
    let all: Vec<i32> = logs.iter().filter_map(|l| now(l)).collect();
    if all.contains(&LOST) { Some(LOST) } else { all.into_iter().max() }
}

// ---- the list -----------------------------------------------------------------------------------

/// The servers and the text they were read from.
static SERVERS: Mutex<(String, Vec<Arc<Server>>)> = Mutex::new((String::new(), Vec::new()));

pub fn servers() -> Vec<Arc<Server>> {
    lock(&SERVERS).1.clone()
}

/// "address<TAB>name" of each, one after the other.
fn parse(text: &str) -> Vec<Entry> {
    let parts: Vec<&str> = text.split('\t').map(str::trim).collect();
    let line = |p: &[&str]| Entry { host: host(p[0]), name: p.get(1).copied().unwrap_or_default().to_owned(), on: !p[0].starts_with(OFF) };
    parts.chunks(2).map(line).filter(|s| !s.host.is_empty() && s.host != NONE).take(MOST).collect()
}

/// The list as it was kept: never empty, and never without a server that is on.
fn whole(kept: &str) -> Vec<Entry> {
    let mut list = parse(kept);
    if list.is_empty() {
        list = parse(FIRST);
    }
    if !list.iter().any(|s| s.on) {
        list[0].on = true;
    }
    list
}

pub fn list() -> Vec<Entry> {
    whole(&shared::setting(SETTING))
}

/// How many of these lines are pinged.
pub fn active(list: &[Entry]) -> usize {
    list.iter().filter(|s| s.on && !host(&s.host).is_empty()).count()
}

pub fn keep(list: &[Entry]) {
    if active(list) > 0 && parse(&written(list)) != self::list() {
        shared::keep(SETTING, &written(list));
    }
}

fn written(list: &[Entry]) -> String {
    let off = |s: &Entry| if s.on { String::new() } else { OFF.to_string() };
    list.iter().filter(|s| !host(&s.host).is_empty()).map(|s| format!("{}{}\t{}", off(s), host(&s.host), s.name.replace(['\t', '\r', '\n'], " ").trim())).collect::<Vec<_>>().join("\t")
}

/// The address alone, also of a pasted link or one with a port.
fn host(text: &str) -> String {
    let t = text.trim().trim_start_matches(OFF);
    let t = t.split_once("://").map_or(t, |t| t.1);
    let t = t.split(['/', '?', '#', ' ', '\t']).next().unwrap_or_default();
    // More than one colon: IPv6.
    if t.matches(':').count() == 1 { t.split(':').next().unwrap_or_default().to_owned() } else { t.trim_matches(['[', ']']).to_owned() }
}

/// Pings what is on the list now. A server that stays on it keeps its answers.
pub fn follow() {
    let text = shared::setting(SETTING);
    let mut all = lock(&SERVERS);
    if all.0 == text && !all.1.is_empty() {
        return;
    }
    let mut old = std::mem::take(&mut all.1);
    all.0 = text;
    for Entry { host, name, .. } in list().into_iter().filter(|s| s.on) {
        let name = if name.is_empty() { host.clone() } else { name };
        let kept = old.iter().position(|s| s.host == host).map(|i| old.swap_remove(i));
        all.1.push(match kept {
            Some(s) if s.name == name => s,
            kept => {
                let log = kept.map(|s| {
                    s.gone.store(true, Ordering::Relaxed);
                    s.log().into()
                });
                let s = Arc::new(Server { host, name, log: Mutex::new(log.unwrap_or_default()), gone: AtomicBool::new(false) });
                let of = s.clone();
                let _ = std::thread::Builder::new().name("ping".into()).spawn(move || of.run());
                s
            }
        });
    }
    old.iter().for_each(|s| s.gone.store(true, Ordering::Relaxed));
}

/// The add-on ends. A thread that still waits for an answer ends after it (the DLL stays loaded).
pub fn end() {
    let mut all = lock(&SERVERS);
    all.1.drain(..).for_each(|s| s.gone.store(true, Ordering::Relaxed));
}

// ---- one ping -----------------------------------------------------------------------------------

/// IPv4 where there is a choice.
fn address(host: &str) -> Option<IpAddr> {
    if let Ok(a) = host.parse() {
        return Some(a);
    }
    let all: Vec<IpAddr> = (host, 0).to_socket_addrs().ok()?.map(|a| a.ip()).collect();
    all.iter().find(|a| a.is_ipv4()).or(all.first()).copied()
}

struct Icmp(HANDLE);

impl Drop for Icmp {
    fn drop(&mut self) {
        let _ = unsafe { IcmpCloseHandle(self.0) };
    }
}

/// The milliseconds the answer took; none when there was none.
fn echo(to: IpAddr) -> Option<u32> {
    match to {
        IpAddr::V4(a) => echo4(a),
        IpAddr::V6(a) => echo6(a),
    }
}

const DATA: [u8; 32] = *b"abcdefghijklmnopqrstuvwabcdefghi";
/// Room for a reply, its data and an error message; aligned for the structures in it.
type Reply = [u64; 32];

fn echo4(to: Ipv4Addr) -> Option<u32> {
    let mut reply: Reply = [0; 32];
    unsafe {
        let icmp = Icmp(IcmpCreateFile().ok()?);
        let n = IcmpSendEcho(icmp.0, u32::from_ne_bytes(to.octets()), DATA.as_ptr().cast(), DATA.len() as u16, None, reply.as_mut_ptr().cast(), size_of::<Reply>() as u32, TIMEOUT);
        let r = &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>();
        (n > 0 && r.Status == 0).then_some(r.RoundTripTime)
    }
}

fn echo6(to: Ipv6Addr) -> Option<u32> {
    let mut reply: Reply = [0; 32];
    let from = SOCKADDR_IN6 { sin6_family: AF_INET6, ..Default::default() };
    let mut dest = from;
    dest.sin6_addr.u.Byte = to.octets();
    unsafe {
        let icmp = Icmp(Icmp6CreateFile().ok()?);
        let n = Icmp6SendEcho2(icmp.0, None, None, None, &from, &dest, DATA.as_ptr().cast::<c_void>(), DATA.len() as u16, None, reply.as_mut_ptr().cast(), size_of::<Reply>() as u32, TIMEOUT);
        let r = &*reply.as_ptr().cast::<ICMPV6_ECHO_REPLY_LH>();
        (n > 0 && r.Status == 0).then_some(r.RoundTripTime)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_found_in_what_was_pasted() {
        for (text, is) in [("https://example.com/a?b=1", "example.com"), ("1.1.1.1:443", "1.1.1.1"), ("  8.8.8.8 ", "8.8.8.8"), ("2606:4700::1111", "2606:4700::1111"), ("[::1]", "::1"), ("example.com#x", "example.com"), ("", "")] {
            assert_eq!(host(text), is, "{text}");
        }
    }

    #[test]
    fn the_list_comes_back_as_it_was_kept() {
        let own = |a: &str, n: &str| Entry { host: a.to_owned(), name: n.to_owned(), on: true };
        assert_eq!(parse(FIRST).len(), 3);
        let list = vec![own("1.1.1.1", ""), own("example.com", "My = server"), own("::1", "x")];
        assert_eq!(parse(&written(&list)), list);
        // Without an address it is no server; a tab in a name does not make two of it.
        assert_eq!(parse(&written(&[own(" ", "x"), own("a.b", "c\td")])), [own("a.b", "c d")]);
        // One that is switched off stays on the list, with its name.
        let two = vec![own("a.b", "n"), Entry { on: false, ..own("c.d", "off") }];
        assert_eq!((parse(&written(&two)), active(&two)), (two.clone(), 1));
        assert_eq!(parse(&written(&vec![own("a.b", "n"); 20])).len(), MOST);
    }

    #[test]
    fn one_server_is_always_pinged() {
        assert_eq!(whole(""), parse(FIRST));
        assert_eq!(whole(NONE), parse(FIRST));
        assert_eq!(whole("!a.b\tn\t!c.d\tm").iter().map(|s| s.on).collect::<Vec<_>>(), [true, false]);
        assert_eq!(active(&whole("a.b\tn\t!c.d\tm")), 1);
    }

    #[test]
    fn one_lost_answer_is_not_an_outage() {
        assert_eq!(now(&[]), None);
        assert_eq!(now(&[LOST]), Some(LOST));
        assert_eq!(now(&[20, LOST]), Some(20));
        assert_eq!(now(&[20, LOST, LOST]), Some(LOST));
        assert_eq!(now(&[LOST, 30]), Some(30));
        assert_eq!(worst(&[vec![20], vec![], vec![35, LOST]]), Some(35));
        assert_eq!(worst(&[vec![20], vec![LOST, LOST]]), Some(LOST));
        assert_eq!(worst(&[vec![]]), None);
    }

    #[test]
    fn this_pc_answers() {
        assert!(echo(IpAddr::V4(Ipv4Addr::LOCALHOST)).is_some_and(|ms| ms < 100));
        // A VPN may leave IPv6 unanswered, also here: then it is lost.
        assert!(echo(IpAddr::V6(Ipv6Addr::LOCALHOST)).is_none_or(|ms| ms < 100));
        assert!(address("localhost").is_some_and(|a| a.is_loopback()));
        assert!(address("no such name.invalid").is_none());
    }
}
