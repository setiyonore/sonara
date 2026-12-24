use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::Value;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig};

use crate::{Error, Result};

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Network(e.to_string())
    }
}

#[derive(Clone)]
pub struct Http {
    agent: Agent,
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

impl Http {
    pub fn new() -> Self {
        // `ring` dipilih alih-alih aws-lc-rs karena lebih mudah dikompilasi
        // silang ke Android dan Windows.
        #[allow(deprecated)] // usang karena belum pascakuantum, tetap aman untuk TLS 1.3
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(crypto)
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(15)))
            .timeout_recv_body(Some(Duration::from_secs(30)))
            .build()
            .new_agent();
        Self { agent }
    }

    pub fn get_text(&self, url: &str, headers: &[(&str, &str)]) -> Result<String> {
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        Ok(req.call()?.body_mut().read_to_string()?)
    }

    /// `None` kalau server menjawab 404.
    pub fn get_json<T: DeserializeOwned>(
        &self,
        url: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<Option<T>> {
        let mut req = self.agent.get(url);
        for (k, v) in query {
            req = req.query(*k, *v);
        }
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        match req.call() {
            Ok(mut res) => Ok(Some(res.body_mut().read_json()?)),
            Err(ureq::Error::StatusCode(404)) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &Value) -> Result<Value> {
        let mut req = self.agent.post(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let mut res = req.send_json(body)?;
        Ok(res.body_mut().with_config().limit(20 << 20).read_json()?)
    }

    /// Mengunduh berkas besar secara streaming ke `dest` (lewat berkas `.part`
    /// sementara lalu dipindah atomis). Memanggil `on_progress(terunduh, total)`.
    pub fn download(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        dest: &Path,
        mut on_progress: impl FnMut(u64, Option<u64>),
    ) -> Result<u64> {
        if !url.starts_with("https://") {
            return Err(Error::Network("tautan unduhan harus memakai HTTPS".into()));
        }
        #[allow(deprecated)]
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(crypto)
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .build()
            .new_agent();

        let mut req = agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let mut res = req.call()?;
        let total = res
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());

        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut part = dest.as_os_str().to_os_string();
        part.push(".part");
        let part_path = std::path::PathBuf::from(part);

        let result = (|| -> Result<u64> {
            let mut file = File::create(&part_path)?;
            let mut reader = res.body_mut().as_reader();
            let mut buf = [0u8; 64 * 1024];
            let mut written = 0u64;
            let mut last_report = 0u64;
            on_progress(0, total);
            loop {
                let n = reader.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                file.write_all(&buf[..n])?;
                written += n as u64;
                if written - last_report >= 128 * 1024 {
                    last_report = written;
                    on_progress(written, total);
                }
            }
            file.flush()?;
            drop(file);
            on_progress(written, total);
            fs::rename(&part_path, dest)?;
            Ok(written)
        })();

        if result.is_err() {
            let _ = fs::remove_file(&part_path);
        }
        result
    }

    fn get_range(&self, url: &str, agent: &str, from: u64, to: u64) -> Result<Vec<u8>> {
        let mut res = self
            .agent
            .get(url)
            .header("User-Agent", agent)
            .header("Range", format!("bytes={from}-{to}"))
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(code @ 400..=499) => Error::Refused(code),
                e => e.into(),
            })?;
        if res.status() != 206 && from != 0 {
            return Err(Error::Network(format!(
                "server menolak rentang ({})",
                res.status()
            )));
        }
        let want = to - from + 1;
        let mut buf = Vec::with_capacity(want as usize);
        res.body_mut()
            .as_reader()
            .take(want)
            .read_to_end(&mut buf)?;
        Ok(buf)
    }
}

const CHUNK: u64 = 256 * 1024;
const RETRIES: u32 = 3;
const RENEWALS: u32 = 2;

/// Alamat sebuah berkas HTTP yang panjangnya sudah diketahui.
#[derive(Debug, Clone)]
pub struct Link {
    pub url: String,
    pub user_agent: String,
    pub len: u64,
}

/// Meminta alamat baru saat yang lama kedaluwarsa di tengah unduhan.
pub type Renew = Box<dyn Fn() -> Result<Link> + Send>;

struct State {
    chunks: Vec<Option<Arc<[u8]>>>,
    /// Potongan yang sedang dibutuhkan pembaca. Unduhan mengikuti angka ini.
    wanted: usize,
    error: Option<String>,
    closed: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Berkas HTTP yang bisa dibaca dan dilompati sambil diunduh di latar.
/// Potongan yang sudah turun disimpan di memori sampai objek ini dibuang.
pub struct RemoteFile {
    shared: Arc<Shared>,
    len: u64,
    pos: u64,
}

impl RemoteFile {
    pub fn open(http: Http, link: Link, renew: Option<Renew>) -> Self {
        let len = link.len;
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                chunks: vec![None; len.div_ceil(CHUNK) as usize],
                wanted: 0,
                error: None,
                closed: false,
            }),
            changed: Condvar::new(),
        });
        let worker = shared.clone();
        let spawned = thread::Builder::new()
            .name("sonara-unduh".into())
            .spawn(move || download(&worker, &http, link, renew));
        if let Err(e) = spawned {
            shared.lock().error = Some(e.to_string());
        }
        Self {
            shared,
            len,
            pos: 0,
        }
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Satu potongan, dengan beberapa percobaan. Penolakan (4xx) tidak diulang
/// karena alamat yang sama akan terus ditolak.
fn fetch(http: &Http, link: &Link, index: usize) -> Result<Vec<u8>> {
    let from = index as u64 * CHUNK;
    let to = (from + CHUNK).min(link.len) - 1;
    let mut attempt = 0;
    loop {
        let e = match http.get_range(&link.url, &link.user_agent, from, to) {
            Ok(b) if b.len() as u64 == to - from + 1 => return Ok(b),
            Ok(b) => Error::Network(format!("potongan terputus di {} byte", b.len())),
            Err(e) => e,
        };
        attempt += 1;
        if attempt >= RETRIES || matches!(e, Error::Refused(_)) {
            return Err(e);
        }
        log::debug!("potongan {index} gagal: {e}");
        thread::sleep(Duration::from_millis(300 << attempt));
    }
}

fn download(shared: &Shared, http: &Http, mut link: Link, renew: Option<Renew>) {
    let mut renewals = 0;
    loop {
        let index = {
            let mut st = shared.lock();
            loop {
                if st.closed {
                    return;
                }
                // Dari posisi pembaca ke akhir dulu, baru bagian yang terlewat.
                let (before, after) = st.chunks.split_at(st.wanted.min(st.chunks.len()));
                let next = after
                    .iter()
                    .position(Option::is_none)
                    .map(|i| i + before.len())
                    .or_else(|| before.iter().position(Option::is_none));
                match next {
                    Some(i) if st.error.is_none() => break i,
                    None => return,
                    _ => {
                        st = shared
                            .changed
                            .wait(st)
                            .unwrap_or_else(PoisonError::into_inner);
                    }
                }
            }
        };
        let got = loop {
            let e = match fetch(http, &link, index) {
                Ok(b) => break Ok(b),
                Err(e) => e,
            };
            let Some(renew) = renew.as_ref().filter(|_| renewals < RENEWALS) else {
                break Err(e.to_string());
            };
            renewals += 1;
            log::info!("alamat audio diperbarui setelah: {e}");
            match renew() {
                Ok(fresh) if fresh.len == link.len => link = fresh,
                Ok(_) => break Err("isi berkas berubah di tengah unduhan".into()),
                Err(e) => break Err(e.to_string()),
            }
        };
        let mut st = shared.lock();
        match got {
            Ok(b) => st.chunks[index] = Some(b.into()),
            Err(e) => st.error = Some(e),
        }
        shared.changed.notify_all();
    }
}

impl Read for RemoteFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let index = (self.pos / CHUNK) as usize;
        let mut st = self.shared.lock();
        st.wanted = index;
        let chunk = loop {
            if let Some(c) = &st.chunks[index] {
                break c.clone();
            }
            if let Some(e) = &st.error {
                return Err(io::Error::other(e.clone()));
            }
            st = self
                .shared
                .changed
                .wait(st)
                .unwrap_or_else(PoisonError::into_inner);
        };
        drop(st);
        let at = (self.pos % CHUNK) as usize;
        let n = buf.len().min(chunk.len() - at);
        buf[..n].copy_from_slice(&chunk[at..at + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for RemoteFile {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let to = match pos {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.len.checked_add_signed(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
        };
        self.pos = to.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok(self.pos)
    }
}

impl Drop for RemoteFile {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Server kecil yang melayani rentang byte, dan sengaja gagal sekali.
    fn serve(body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", listener.local_addr().unwrap());
        thread::spawn(move || {
            for (n, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let mut range = (0usize, body.len() - 1);
                for line in BufReader::new(stream.try_clone().unwrap()).lines() {
                    let line = line.unwrap().to_lowercase();
                    if let Some(r) = line.strip_prefix("range: bytes=") {
                        let (a, b) = r.split_once('-').unwrap();
                        range = (a.parse().unwrap(), b.parse().unwrap());
                    }
                    if line.is_empty() {
                        break;
                    }
                }
                if n == 1 {
                    let _ = stream.write_all(
                        b"HTTP/1.1 503 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }
                let part = &body[range.0..=range.1];
                let head = format!(
                    "HTTP/1.1 206 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    part.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(part);
            }
        });
        url
    }

    fn link(url: String, body: &[u8]) -> Link {
        Link {
            url,
            user_agent: "uji".into(),
            len: body.len() as u64,
        }
    }

    /// Menerima dua potongan pertama lalu menolak semuanya dengan 403.
    fn serve_expiring(body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", listener.local_addr().unwrap());
        thread::spawn(move || {
            for (n, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
                if n >= 2 {
                    let _ = stream.write_all(
                        b"HTTP/1.1 403 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }
                let part = &body[n * CHUNK as usize..(n + 1) * CHUNK as usize];
                let head = format!(
                    "HTTP/1.1 206 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    part.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(part);
            }
        });
        url
    }

    #[test]
    fn alamat_yang_kedaluwarsa_diperbarui_di_tengah_lagu() {
        let body: Vec<u8> = (0..CHUNK as usize * 4 + 99)
            .map(|i| (i % 253) as u8)
            .collect();
        let fresh = link(serve(body.clone()), &body);
        let renew: Renew = Box::new(move || Ok(fresh.clone()));
        let old = link(serve_expiring(body.clone()), &body);
        let mut all = Vec::new();
        RemoteFile::open(Http::new(), old.clone(), Some(renew))
            .read_to_end(&mut all)
            .unwrap();
        assert!(all == body, "lagu harus utuh");

        let stale = link(serve_expiring(body.clone()), &body);
        let same = stale.clone();
        let renew: Renew = Box::new(move || Ok(same.clone()));
        let failed = RemoteFile::open(Http::new(), stale, Some(renew)).read_to_end(&mut all);
        assert!(
            failed.is_err(),
            "penolakan terus-menerus tidak boleh berputar tanpa henti"
        );
    }

    #[test]
    fn membaca_dan_melompat_sambil_mengunduh() {
        let body: Vec<u8> = (0..CHUNK as usize * 3 + 1234)
            .map(|i| (i * 7 % 251) as u8)
            .collect();
        let url = serve(body.clone());
        let mut f = RemoteFile::open(Http::new(), link(url, &body), None);

        f.seek(SeekFrom::End(-100)).unwrap();
        let mut tail = Vec::new();
        f.read_to_end(&mut tail).unwrap();
        assert_eq!(tail, body[body.len() - 100..]);

        f.seek(SeekFrom::Start(0)).unwrap();
        let mut all = Vec::new();
        f.read_to_end(&mut all).unwrap();
        assert!(all == body, "isi harus utuh walau satu permintaan gagal");
    }
}
