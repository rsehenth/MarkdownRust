//! The only network access of the program: remote images, the PlantUML server and the updates of
//! `updates.rs`. The first two are off until the person turns them on in Preferences, as in Markdown
//! Core 1.3.0; updates run when the person asks, or once a day if they choose so.
use crate::settings::Settings;
use flate2::{Compression, write::DeflateEncoder};
use std::ffi::c_void;
use std::io::Write;
use std::time::{Duration, Instant};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

pub const PLANTUML_SERVER: &str = "https://www.plantuml.com/plantuml";
const TIMEOUT: Duration = Duration::from_secs(15);
const LARGEST: usize = 20 * 1024 * 1024;

/// What the person allowed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Net {
    pub images: bool,
    /// The address of the server, only when online drawing is on.
    pub plantuml: Option<String>,
}

pub fn is_remote(address: &str) -> bool {
    let start = address.trim_start().get(..8).unwrap_or(address).to_ascii_lowercase();
    start.starts_with("https://") || start.starts_with("http://")
}

struct Address {
    secure: bool,
    host: String,
    port: u16,
    path: String,
}

/// Accepts plain `http` and `https` addresses, without a name and password in them.
fn parse(address: &str) -> Option<Address> {
    let address = address.trim();
    if address.len() > 24_000 || address.contains(|c: char| c.is_control() || c == '\\' || c == ' ') {
        return None;
    }
    let (scheme, rest) = address.split_once("://")?;
    let secure = match scheme.to_ascii_lowercase().as_str() {
        "https" => true,
        "http" => false,
        _ => return None,
    };
    let rest = rest.split('#').next().unwrap_or_default();
    let at = rest.find(['/', '?']).unwrap_or(rest.len());
    let (place, path) = rest.split_at(at);
    let ipv6_end = place.rfind(']').unwrap_or(0);
    let (host, port) = match place[ipv6_end..].rfind(':') {
        Some(at) => (&place[..ipv6_end + at], place[ipv6_end + at + 1..].parse().ok()?),
        None => (place, if secure { 443 } else { 80 }),
    };
    if host.is_empty() || host.contains('@') {
        return None;
    }
    let slash = if path.starts_with('/') { "" } else { "/" };
    Some(Address { secure, host: host.into(), port, path: format!("{slash}{path}") })
}

/// The server must use HTTPS, unless it runs on this computer.
pub fn valid_server(server: &str) -> Option<String> {
    let server = server.trim().trim_end_matches('/');
    let address = parse(server)?;
    let local = ["localhost", "127.0.0.1", "[::1]"].contains(&address.host.as_str());
    let plain = !server.contains(['?', '#']) && server.len() < 520;
    (plain && (address.secure || local)).then(|| server.to_owned())
}

struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Option<Self> {
        (!handle.is_null()).then_some(Self(handle))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// What the server said, besides the body.
pub struct Answer {
    pub status: u32,
    pub location: Option<String>,
}

/// Asks for one address, without cookies, credentials or, unless `redirects`, another address. The
/// body of a good answer goes to `take` in parts; `false` from it ends the transfer.
/// Blocks: call it outside the interface thread.
pub fn get(
    address: &str,
    redirects: bool,
    headers: &str,
    longest: Duration,
    take: &mut dyn FnMut(&[u8]) -> bool,
) -> Option<Answer> {
    let address = parse(address)?;
    let begin = Instant::now();
    let milliseconds = TIMEOUT.as_millis() as i32;
    let headers: Vec<u16> = headers.encode_utf16().collect();
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Markdown Rust"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, milliseconds, milliseconds, milliseconds, milliseconds).ok()?;
        let host = HSTRING::from(address.host);
        let connection = Handle::new(WinHttpConnect(session.0, &host, address.port, 0))?;
        let flags = if address.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &HSTRING::from(address.path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        let mut off = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION;
        if !redirects {
            off |= WINHTTP_DISABLE_REDIRECTS;
        }
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off.to_ne_bytes())).ok()?;
        let headers = (!headers.is_empty()).then_some(headers.as_slice());
        WinHttpSendRequest(request.0, headers, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
        if status != 200 {
            let mut text = vec![0u16; 8192];
            let mut size = text.len() as u32 * 2;
            let found = WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_LOCATION,
                PCWSTR::null(),
                Some(text.as_mut_ptr().cast()),
                &mut size,
                std::ptr::null_mut(),
            );
            let location = found.is_ok().then(|| String::from_utf16_lossy(&text[..size as usize / 2]));
            return Some(Answer { status, location });
        }
        let mut part = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut read).ok()?;
            if read == 0 {
                return Some(Answer { status, location: None });
            }
            if !take(&part[..read as usize]) || begin.elapsed() > longest {
                return None;
            }
        }
    }
}

fn fetch(address: &str, redirects: bool) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let answer = get(address, redirects, "", TIMEOUT * 2, &mut |part| {
        data.extend(part);
        data.len() <= LARGEST
    })?;
    (answer.status == 200).then_some(data)
}

/// The form of a diagram that a PlantUML server reads: raw deflate in its own base 64.
fn encode(source: &str) -> Option<String> {
    const DIGITS: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_";
    let mut deflate = DeflateEncoder::new(Vec::new(), Compression::best());
    deflate.write_all(source.as_bytes()).ok()?;
    let bytes = deflate.finish().ok()?;
    let mut text = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for group in bytes.chunks(3) {
        let byte = |at: usize| u32::from(group.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        text.extend([18, 12, 6, 0].map(|shift| char::from(DIGITS[(bits >> shift) as usize & 63])));
    }
    (text.len() <= 20_000).then_some(text)
}

impl Net {
    pub fn of(settings: &Settings) -> Self {
        Self {
            images: settings.remote_images,
            plantuml: settings
                .plantuml_online
                .then(|| valid_server(&settings.plantuml_server))
                .flatten(),
        }
    }

    pub fn image(&self, address: &str) -> Option<Vec<u8>> {
        (self.images && is_remote(address)).then(|| fetch(address, true)).flatten()
    }

    /// The diagram as SVG. Its text goes to the server the person configured, and to no other.
    pub fn plantuml(&self, source: &str) -> Option<String> {
        let server = self.plantuml.as_ref()?;
        let svg = fetch(&format!("{server}/svg/{}", encode(source)?), false)?;
        String::from_utf8(svg).ok().filter(|svg| svg.contains("<svg"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn only_plain_addresses_are_accepted() {
        let good = parse("https://e.com:8443/a?b#c").unwrap();
        assert_eq!((good.host.as_str(), good.port, good.path.as_str()), ("e.com", 8443, "/a?b"));
        assert_eq!(parse("http://[::1]:80/x").unwrap().host, "[::1]");
        for bad in ["ftp://e.com", "https://u:p@e.com/", "https:///x", "https://e.com\\@f.com/", "file:///c:/x"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
        assert_eq!(valid_server(" https://e.com/plantuml/ ").as_deref(), Some("https://e.com/plantuml"));
        assert!(valid_server("http://e.com/plantuml").is_none(), "not encrypted");
        assert!(valid_server("http://localhost:8080").is_some());
    }

    #[test]
    fn nothing_is_asked_while_it_is_off() {
        let off = Net::default();
        assert_eq!(off.image("https://e.com/a.png"), None);
        assert_eq!(off.plantuml("a -> b"), None);
        assert_eq!(Net::of(&Settings::default()), off);
    }

    /// A server of our own on this computer, so the test reaches no other.
    #[test]
    fn a_diagram_travels_as_the_server_reads_it() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let place = format!("http://127.0.0.1:{}/plantuml", server.local_addr().unwrap().port());
        let answer = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut request = [0; 4096];
            let size = stream.read(&mut request).unwrap();
            let body = "<svg xmlns='http://www.w3.org/2000/svg'/>";
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&request[..size]).into_owned()
        });
        let net = Net { images: false, plantuml: valid_server(&place) };
        assert!(net.plantuml("Bob -> Alice : hello").is_some());
        let request = answer.join().unwrap();
        let code = request.split("/svg/").nth(1).unwrap().split(' ').next().unwrap();
        // The published example of plantuml.com, which has the same bytes.
        assert_eq!(code, "SyfFKj2rKt3CoKnELR1Io4ZDoSa70000");
        assert!(!request.to_lowercase().contains("cookie"));
    }
}
