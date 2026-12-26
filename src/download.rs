use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::filename;

#[derive(Debug)]
pub enum DownloadError {
    Cancelled,
    Directory(String),
    Temp(String),
    Http(String),
    ShortBody,
    Commit(String),
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DownloadError::Cancelled => write!(f, "cancelled"),
            DownloadError::Directory(e) => write!(f, "download directory problem: {e}"),
            DownloadError::Temp(e) => write!(f, "cannot create temporary file: {e}"),
            DownloadError::Http(e) => write!(f, "download failed: {e}"),
            DownloadError::ShortBody => write!(f, "download ended before the expected size"),
            DownloadError::Commit(e) => write!(f, "cannot save downloaded file: {e}"),
        }
    }
}

pub struct Request {
    pub url: String,
    pub dir: PathBuf,
    pub base_name: String,
    pub task_id: u64,
    pub cache: Option<PathBuf>,
    pub cancel: Arc<AtomicBool>,
    pub expected: Option<u64>,
}

pub fn run(
    agent: &ureq::Agent,
    req: &Request,
    on_progress: impl Fn(u64, Option<u64>),
) -> Result<PathBuf, DownloadError> {
    let url = &req.url;
    let dir = &req.dir;
    let base_name = &req.base_name;
    let task_id = req.task_id;
    let cancel = &req.cancel;
    let expected = req.expected;
    if cancel.load(Ordering::Relaxed) {
        return Err(DownloadError::Cancelled);
    }
    if !dir.is_dir() {
        return Err(DownloadError::Directory(format!(
            "not a directory: {}",
            dir.display()
        )));
    }
    let temp_path = dir.join(format!(".jarwalls-{}-{}.part", std::process::id(), task_id));
    let mut file = File::create(&temp_path).map_err(|e| DownloadError::Temp(e.to_string()))?;

    let outcome = match req.cache.as_ref().filter(|p| p.is_file()) {
        Some(cache) => match copy_cached(cache, &mut file, cancel, &on_progress) {
            Ok(done) => Ok(done),
            Err(_) => {
                let _ = file.set_len(0);
                let _ = file.seek(SeekFrom::Start(0));
                network_stream(agent, url, &mut file, cancel, expected, &on_progress)
            }
        },
        None => network_stream(agent, url, &mut file, cancel, expected, &on_progress),
    };

    match outcome {
        Ok(done) => {
            drop(file);
            if let Some(exp) = expected {
                if done != exp {
                    let _ = std::fs::remove_file(&temp_path);
                    return Err(DownloadError::ShortBody);
                }
            }
            let mut last_err: Option<std::io::Error> = None;
            for n in std::iter::once(0u32).chain(2..=999u32) {
                let candidate = dir.join(filename::with_suffix(base_name, n));
                match std::fs::hard_link(&temp_path, &candidate) {
                    Ok(()) => {
                        let _ = std::fs::remove_file(&temp_path);
                        return Ok(candidate);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        last_err = Some(e);
                    }
                    Err(e) => {
                        last_err = Some(e);
                        break;
                    }
                }
            }
            let _ = std::fs::remove_file(&temp_path);
            Err(DownloadError::Commit(
                last_err
                    .map(|e| e.to_string())
                    .unwrap_or_else(|| "no free file name".to_string()),
            ))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&temp_path);
            Err(e)
        }
    }
}

fn copy_cached(
    path: &std::path::Path,
    file: &mut File,
    cancel: &AtomicBool,
    on_progress: &impl Fn(u64, Option<u64>),
) -> Result<u64, DownloadError> {
    let mut src = File::open(path).map_err(|e| DownloadError::Http(e.to_string()))?;
    let total = src
        .metadata()
        .map(|m| m.len())
        .map_err(|e| DownloadError::Http(e.to_string()))?;
    let mut buf = [0u8; 64 * 1024];
    let mut done: u64 = 0;
    let mut last_report = Instant::now() - Duration::from_secs(1);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        let n = src
            .read(&mut buf)
            .map_err(|e| DownloadError::Http(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| DownloadError::Http(e.to_string()))?;
        done += n as u64;
        if last_report.elapsed() >= Duration::from_millis(100) {
            on_progress(done, Some(total));
            last_report = Instant::now();
        }
    }
    on_progress(done, Some(total));
    Ok(done)
}

fn network_stream(
    agent: &ureq::Agent,
    url: &str,
    file: &mut File,
    cancel: &AtomicBool,
    expected: Option<u64>,
    on_progress: &impl Fn(u64, Option<u64>),
) -> Result<u64, DownloadError> {
    let resp = agent.get(url).call().map_err(|e| match e {
        ureq::Error::Status(code, _) => DownloadError::Http(format!("HTTP {code}")),
        ureq::Error::Transport(t) => DownloadError::Http(t.to_string()),
    })?;
    if resp.status() != 200 {
        return Err(DownloadError::Http(format!("HTTP {}", resp.status())));
    }
    let mut reader = resp.into_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut done: u64 = 0;
    let mut last_report = Instant::now() - Duration::from_secs(1);
    let mut last_byte = Instant::now();
    let mut read_err: Option<std::io::Error> = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        if last_byte.elapsed() > Duration::from_secs(30) {
            return Err(DownloadError::Http("download stalled".to_string()));
        }
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                read_err = Some(e);
                break;
            }
        };
        if n == 0 {
            break;
        }
        last_byte = Instant::now();
        file.write_all(&buf[..n])
            .map_err(|e| DownloadError::Http(e.to_string()))?;
        done += n as u64;
        if last_report.elapsed() >= Duration::from_millis(100) {
            on_progress(done, None);
            last_report = Instant::now();
        }
    }
    on_progress(done, expected);
    match read_err {
        Some(e) if expected.is_none_or(|x| done == x) => Err(DownloadError::Http(e.to_string())),
        _ => Ok(done),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write as IoWrite};
    use std::net::{Shutdown, TcpListener};
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::thread;

    fn serve(body: &'static [u8], content_length: Option<usize>, connections: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let clen = content_length
            .map(|c| format!("Content-Length: {c}\r\n"))
            .unwrap_or_default();
        thread::spawn(move || {
            for _ in 0..connections {
                let (mut stream, _) = listener.accept().unwrap();
                // Read the whole request head before answering. Replying and
                // closing while request bytes are unread makes Windows reset
                // the connection (os error 10053) and macOS can drop the
                // body, which the client reports as a failed or short download.
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    match reader.read_line(&mut line) {
                        Ok(0) | Err(_) => break,
                        Ok(_) if line == "\r\n" || line == "\n" => break,
                        Ok(_) => {}
                    }
                }
                let head = format!("HTTP/1.1 200 OK\r\n{clen}Connection: close\r\n\r\n");
                let mut out = Vec::new();
                out.extend_from_slice(head.as_bytes());
                out.extend_from_slice(body);
                let _ = stream.write_all(&out);
                let _ = stream.flush();
                // Close our side cleanly so the client sees a normal end of body.
                let _ = stream.shutdown(Shutdown::Write);
            }
        });
        format!("http://{addr}/")
    }

    fn req(
        url: &str,
        dir: &Path,
        base: &str,
        task: u64,
        cancel: Arc<AtomicBool>,
        expected: Option<u64>,
    ) -> Request {
        Request {
            url: url.to_string(),
            dir: dir.to_path_buf(),
            base_name: base.to_string(),
            task_id: task,
            cache: None,
            cancel,
            expected,
        }
    }

    #[test]
    fn downloads_and_commits() {
        let url = serve(b"hello!", Some(6), 1);
        let agent = ureq::AgentBuilder::new().build();
        let dir = std::env::temp_dir().join(format!("jarwalls-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let request = req(
            &url,
            &dir,
            "tags-by-unknown.jpg",
            1,
            Arc::new(AtomicBool::new(false)),
            Some(6),
        );
        let path = run(&agent, &request, |_, _| {}).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"hello!");
        assert!(path.ends_with("tags-by-unknown.jpg"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn collision_gets_suffix() {
        let url = serve(b"abc", Some(3), 2);
        let agent = ureq::AgentBuilder::new().build();
        let dir = std::env::temp_dir().join(format!("jarwalls-dl2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let r1 = req(
            &url,
            &dir,
            "name-by-x.jpg",
            1,
            Arc::new(AtomicBool::new(false)),
            Some(3),
        );
        let r2 = req(
            &url,
            &dir,
            "name-by-x.jpg",
            2,
            Arc::new(AtomicBool::new(false)),
            Some(3),
        );
        let p1 = run(&agent, &r1, |_, _| {}).unwrap();
        let p2 = run(&agent, &r2, |_, _| {}).unwrap();
        assert!(p1.ends_with("name-by-x.jpg"));
        assert!(p2.ends_with("name-by-x_2.jpg"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cached_copy_skips_network() {
        let dir = std::env::temp_dir().join(format!("jarwalls-dl5-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = dir.join("cached.jpg");
        std::fs::write(&cache, b"cached-bytes").unwrap();
        let mut request = req(
            "http://127.0.0.1:1/",
            &dir,
            "out-by-unknown.jpg",
            5,
            Arc::new(AtomicBool::new(false)),
            None,
        );
        request.cache = Some(cache);
        let path = run(&ureq::AgentBuilder::new().build(), &request, |_, _| {}).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"cached-bytes");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cancelled_before_start_cleans_up() {
        let dir = std::env::temp_dir().join(format!("jarwalls-dl3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let request = req(
            "http://127.0.0.1:1/",
            &dir,
            "x.jpg",
            3,
            Arc::new(AtomicBool::new(true)),
            None,
        );
        let err = run(&ureq::AgentBuilder::new().build(), &request, |_, _| {}).unwrap_err();
        assert!(matches!(err, DownloadError::Cancelled));
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".part"))
            .collect();
        assert!(leftovers.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn short_body_fails() {
        let url = serve(b"abc", Some(6), 1);
        let agent = ureq::AgentBuilder::new().build();
        let dir = std::env::temp_dir().join(format!("jarwalls-dl4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let request = req(
            &url,
            &dir,
            "x.jpg",
            4,
            Arc::new(AtomicBool::new(false)),
            Some(6),
        );
        let err = run(&agent, &request, |_, _| {}).unwrap_err();
        assert!(matches!(err, DownloadError::ShortBody));
        std::fs::remove_dir_all(&dir).ok();
    }
}
