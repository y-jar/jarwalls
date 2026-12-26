use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::Color32;

use crate::download::{self, DownloadError};
use crate::wallhaven::{
    self, Card, FetchError, ResolutionFilter, SearchPage, TagSuggestion, WallpaperDetail,
};

pub struct Decoded {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
    pub accent: Color32,
}

pub enum HtmlJob {
    Search {
        gen: u64,
        page: u32,
        q: String,
        resolution: Option<ResolutionFilter>,
        random: bool,
    },
    Detail {
        gen: u64,
        card: Card,
    },
    TagLookup {
        seq: u64,
        term: String,
    },
    TagCount {
        id: String,
        name: String,
    },
}

pub enum ThumbJob {
    Thumb {
        id: String,
        url: String,
    },
    Showcase {
        key: String,
        path: PathBuf,
        max_dim: u32,
    },
}

pub enum PreviewJob {
    Preview {
        gen: u64,
        url: String,
        id: String,
        ext: String,
        downloads: PathBuf,
        max_dim: u32,
        cache_mode: crate::preview_cache::CacheMode,
        cache_max_bytes: u64,
        cache_max_files: u64,
    },
}

pub enum DownloadJob {
    Start {
        task: u64,
        url: String,
        dir: PathBuf,
        filename: String,
        cache: Option<PathBuf>,
        cancel: Arc<AtomicBool>,
        expected: Option<u64>,
    },
}

#[allow(clippy::large_enum_variant)]
pub enum Event {
    Search {
        gen: u64,
        page: u32,
        result: Result<SearchPage, FetchError>,
    },
    Detail {
        gen: u64,
        result: Result<WallpaperDetail, FetchError>,
    },
    Tags {
        seq: u64,
        term: String,
        result: Result<Vec<TagSuggestion>, FetchError>,
    },
    TagCount {
        id: String,
        result: Result<Option<u64>, FetchError>,
    },
    Thumb {
        id: String,
        result: Result<Decoded, FetchError>,
    },
    ThumbSkipped {
        id: String,
    },
    Showcase {
        key: String,
        result: Result<Decoded, FetchError>,
    },
    Preview {
        gen: u64,
        result: Result<Decoded, FetchError>,
    },
    DownloadProgress {
        task: u64,
        done: u64,
        total: Option<u64>,
    },
    DownloadDone {
        task: u64,
        result: Result<PathBuf, DownloadError>,
    },
    FolderPicked {
        path: Option<PathBuf>,
    },
}

pub struct Channels {
    pub html: SyncSender<HtmlJob>,
    pub thumb: SyncSender<ThumbJob>,
    pub preview: SyncSender<PreviewJob>,
    pub download: SyncSender<DownloadJob>,
    pub events: Receiver<Event>,
    pub ev_tx: SyncSender<Event>,
    pub visible: Arc<Mutex<HashSet<String>>>,
    pub detail_gen: Arc<AtomicU64>,
    pub meter: Arc<Mutex<RequestMeter>>,
}

pub fn start() -> Channels {
    let (html_tx, html_rx) = sync_channel(16);
    let (thumb_tx, thumb_rx) = sync_channel(16);
    let (preview_tx, preview_rx) = sync_channel(8);
    let (dl_tx, dl_rx) = sync_channel(32);
    let (ev_tx, ev_rx) = sync_channel(512);

    let visible = Arc::new(Mutex::new(HashSet::new()));
    let detail_gen = Arc::new(AtomicU64::new(0));
    let meter = Arc::new(Mutex::new(RequestMeter::new()));

    let agent = ureq::AgentBuilder::new()
        .user_agent(concat!("jarwalls/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Duration::from_secs(10))
        .build();

    std::thread::Builder::new()
        .name("html".into())
        .spawn({
            let ev = ev_tx.clone();
            let agent = agent.clone();
            let meter = meter.clone();
            move || html_loop(html_rx, ev, agent, meter)
        })
        .ok();

    let thumb_rx = Arc::new(Mutex::new(thumb_rx));
    for i in 0..4 {
        std::thread::Builder::new()
            .name(format!("thumb{i}"))
            .spawn({
                let rx = thumb_rx.clone();
                let ev = ev_tx.clone();
                let vis = visible.clone();
                let agent = agent.clone();
                move || thumb_loop(rx, ev, vis, agent)
            })
            .ok();
    }

    std::thread::Builder::new()
        .name("preview".into())
        .spawn({
            let ev = ev_tx.clone();
            let gen = detail_gen.clone();
            let agent = agent.clone();
            move || preview_loop(preview_rx, ev, gen, agent)
        })
        .ok();

    std::thread::Builder::new()
        .name("download".into())
        .spawn({
            let ev = ev_tx.clone();
            move || download_loop(dl_rx, ev, agent)
        })
        .ok();

    Channels {
        html: html_tx,
        thumb: thumb_tx,
        preview: preview_tx,
        download: dl_tx,
        events: ev_rx,
        ev_tx,
        visible,
        detail_gen,
        meter,
    }
}

pub struct RequestMeter {
    history: VecDeque<Instant>,
}

impl RequestMeter {
    pub fn new() -> Self {
        Self {
            history: VecDeque::new(),
        }
    }

    fn prune(&mut self, now: Instant, window: Duration) {
        while self
            .history
            .front()
            .map(|t| now.duration_since(*t) >= window)
            .unwrap_or(false)
        {
            self.history.pop_front();
        }
    }

    pub fn status(&self, window: Duration) -> (u32, u32, u64) {
        let now = Instant::now();
        let mut used = 0u32;
        let mut oldest: Option<Instant> = None;
        for t in &self.history {
            if now.duration_since(*t) < window {
                used += 1;
                oldest = Some(*t);
            }
        }
        let reset_secs = match oldest {
            Some(t) => window
                .saturating_sub(now.duration_since(t))
                .as_secs_f32()
                .ceil() as u64,
            None => 0,
        };
        (used, REQUEST_CAP.saturating_sub(used), reset_secs)
    }
}

pub const REQUEST_CAP: u32 = 40;
pub const REQUEST_WINDOW: Duration = Duration::from_secs(60);

fn limiter_wait(meter: &Arc<Mutex<RequestMeter>>) {
    loop {
        let now = Instant::now();
        let mut m = meter.lock().unwrap();
        m.prune(now, REQUEST_WINDOW);
        if (m.history.len() as u32) < REQUEST_CAP {
            m.history.push_back(now);
            return;
        }
        let oldest = *m.history.front().unwrap();
        let wait = REQUEST_WINDOW
            .saturating_sub(now.duration_since(oldest))
            .max(Duration::from_millis(50));
        drop(m);
        std::thread::sleep(wait);
    }
}

fn fetch_html(agent: &ureq::Agent, url: &str) -> Result<String, FetchError> {
    let mut last: Option<FetchError> = None;
    for attempt in 0..=2u32 {
        let attempt_res = (|| -> Result<String, FetchError> {
            let resp = agent
                .get(url)
                .timeout(Duration::from_secs(15))
                .call()
                .map_err(|e| match e {
                    ureq::Error::Status(code, _) => FetchError::Status(code),
                    ureq::Error::Transport(t) => FetchError::Network(t.to_string()),
                })?;
            if resp.status() != 200 {
                return Err(FetchError::Status(resp.status()));
            }
            resp.into_string()
                .map_err(|e| FetchError::Network(e.to_string()))
        })();
        match attempt_res {
            Ok(body) => {
                if wallhaven::is_challenge(&body) {
                    return Err(FetchError::Challenge);
                }
                return Ok(body);
            }
            Err(e) if retryable(&e) => {
                last = Some(e);
                if attempt < 2 {
                    std::thread::sleep(Duration::from_millis(300 * 2u64.pow(attempt)));
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or(FetchError::Network("request failed".into())))
}

fn retryable(e: &FetchError) -> bool {
    matches!(e, FetchError::Network(_))
        || matches!(e, FetchError::Status(429))
        || matches!(e, FetchError::Status(c) if *c >= 500)
}

fn search_result(
    agent: &ureq::Agent,
    meter: &Arc<Mutex<RequestMeter>>,
    q: &str,
    resolution: Option<ResolutionFilter>,
    page: u32,
    random: bool,
) -> Result<SearchPage, FetchError> {
    let api_url = wallhaven::search_api_url(q, resolution, page, random);
    match fetch_html(agent, &api_url) {
        Ok(json) => match wallhaven::parse_search_api(&json) {
            Ok(page_data) => Ok(page_data),
            Err(_) => fallback_search(agent, meter, q, resolution, page, random),
        },
        Err(FetchError::Status(400))
        | Err(FetchError::Status(404))
        | Err(FetchError::Status(410)) => {
            fallback_search(agent, meter, q, resolution, page, random)
        }
        Err(e) => Err(e),
    }
}

fn fallback_search(
    agent: &ureq::Agent,
    meter: &Arc<Mutex<RequestMeter>>,
    q: &str,
    resolution: Option<ResolutionFilter>,
    page: u32,
    random: bool,
) -> Result<SearchPage, FetchError> {
    limiter_wait(meter);
    let url = wallhaven::search_url(q, resolution, page, random);
    fetch_html(agent, &url).and_then(|h| wallhaven::parse_search(&h))
}

fn detail_result(
    agent: &ureq::Agent,
    meter: &Arc<Mutex<RequestMeter>>,
    card: &Card,
) -> Result<WallpaperDetail, FetchError> {
    let api_url = wallhaven::detail_api_url(&card.id);
    match fetch_html(agent, &api_url) {
        Ok(json) => match wallhaven::parse_detail_api(&json, &card.id) {
            Ok(detail) => Ok(detail),
            Err(_) => fallback_detail(agent, meter, card),
        },
        Err(FetchError::Status(400))
        | Err(FetchError::Status(404))
        | Err(FetchError::Status(410)) => fallback_detail(agent, meter, card),
        Err(e) => Err(e),
    }
}

fn fallback_detail(
    agent: &ureq::Agent,
    meter: &Arc<Mutex<RequestMeter>>,
    card: &Card,
) -> Result<WallpaperDetail, FetchError> {
    limiter_wait(meter);
    let url = card.page_url();
    fetch_html(agent, &url).and_then(|h| wallhaven::parse_detail(&h, &card.id))
}

fn tag_count_result(
    agent: &ureq::Agent,
    meter: &Arc<Mutex<RequestMeter>>,
    id: &str,
    name: &str,
) -> Result<Option<u64>, FetchError> {
    let api_url = wallhaven::tag_count_api_url(id);
    match fetch_html(agent, &api_url) {
        Ok(json) => match wallhaven::parse_tag_count_api(&json) {
            Some(count) => Ok(Some(count)),
            None => fallback_tag_count(agent, meter, id, name),
        },
        Err(FetchError::Status(400))
        | Err(FetchError::Status(404))
        | Err(FetchError::Status(410)) => fallback_tag_count(agent, meter, id, name),
        Err(e) => Err(e),
    }
}

fn fallback_tag_count(
    agent: &ureq::Agent,
    meter: &Arc<Mutex<RequestMeter>>,
    id: &str,
    name: &str,
) -> Result<Option<u64>, FetchError> {
    limiter_wait(meter);
    let url = wallhaven::tag_search_url(name);
    fetch_html(agent, &url).map(|h| wallhaven::parse_tag_count(&h, id))
}

fn html_loop(
    rx: Receiver<HtmlJob>,
    ev: SyncSender<Event>,
    agent: ureq::Agent,
    meter: Arc<Mutex<RequestMeter>>,
) {
    while let Ok(job) = rx.recv() {
        limiter_wait(&meter);
        match job {
            HtmlJob::Search {
                gen,
                page,
                q,
                resolution,
                random,
            } => {
                let result = search_result(&agent, &meter, &q, resolution, page, random);
                let _ = ev.send(Event::Search { gen, page, result });
            }
            HtmlJob::Detail { gen, card } => {
                let result = detail_result(&agent, &meter, &card);
                let _ = ev.send(Event::Detail { gen, result });
            }
            HtmlJob::TagLookup { seq, term } => {
                let url = wallhaven::tag_search_url(&term);
                let result = fetch_html(&agent, &url).map(|h| wallhaven::parse_tag_suggestions(&h));
                let _ = ev.send(Event::Tags { seq, term, result });
            }
            HtmlJob::TagCount { id, name } => {
                let result = tag_count_result(&agent, &meter, &id, &name);
                let _ = ev.send(Event::TagCount { id, result });
            }
        }
    }
}

fn fetch_bytes(agent: &ureq::Agent, url: &str, timeout: Duration) -> Result<Vec<u8>, FetchError> {
    let resp = agent
        .get(url)
        .timeout(timeout)
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => FetchError::Status(code),
            ureq::Error::Transport(t) => FetchError::Network(t.to_string()),
        })?;
    if resp.status() != 200 {
        return Err(FetchError::Status(resp.status()));
    }
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| FetchError::Network(e.to_string()))?;
    Ok(bytes)
}

fn fetch_decode(
    agent: &ureq::Agent,
    url: &str,
    timeout: Duration,
    max_dim: Option<u32>,
) -> Result<Decoded, FetchError> {
    let bytes = fetch_bytes(agent, url, timeout)?;
    decode(&bytes, max_dim)
}

fn load_local(path: &std::path::Path, max_dim: u32) -> Result<Decoded, FetchError> {
    let bytes = std::fs::read(path).map_err(|e| FetchError::Network(e.to_string()))?;
    decode(&bytes, Some(max_dim))
}

fn decode(bytes: &[u8], max_dim: Option<u32>) -> Result<Decoded, FetchError> {
    let img = image::load_from_memory(bytes)
        .map_err(|e| FetchError::Parse(format!("image decode: {e}")))?;
    let img = match max_dim {
        Some(m) => {
            let (w, h) = (img.width(), img.height());
            let max = w.max(h);
            if max > m {
                let scale = m as f32 / max as f32;
                img.resize(
                    (w as f32 * scale).max(1.0) as u32,
                    (h as f32 * scale).max(1.0) as u32,
                    image::imageops::FilterType::Triangle,
                )
            } else {
                img
            }
        }
        None => img,
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let accent = crate::theme::extract_accent(rgba.as_raw(), w as usize, h as usize);
    Ok(Decoded {
        size: [w as usize, h as usize],
        rgba: rgba.into_raw(),
        accent,
    })
}

fn thumb_loop(
    rx: Arc<Mutex<Receiver<ThumbJob>>>,
    ev: SyncSender<Event>,
    visible: Arc<Mutex<HashSet<String>>>,
    agent: ureq::Agent,
) {
    loop {
        let job = {
            let lock = rx.lock().unwrap();
            match lock.recv() {
                Ok(j) => j,
                Err(_) => break,
            }
        };
        match job {
            ThumbJob::Thumb { id, url } => {
                let vis = { visible.lock().unwrap().contains(&id) };
                if !vis {
                    let _ = ev.send(Event::ThumbSkipped { id });
                    continue;
                }
                let result = fetch_decode(&agent, &url, Duration::from_secs(20), None);
                let _ = ev.send(Event::Thumb { id, result });
            }
            ThumbJob::Showcase { key, path, max_dim } => {
                let result = load_local(&path, max_dim);
                let _ = ev.send(Event::Showcase { key, result });
            }
        }
    }
}

fn load_preview(
    agent: &ureq::Agent,
    url: &str,
    downloads: &std::path::Path,
    id: &str,
    ext: &str,
    max_dim: u32,
    limits: crate::preview_cache::Limits,
) -> Result<Decoded, FetchError> {
    let bytes = match crate::preview_cache::find_cached(downloads, id) {
        Some(path) => std::fs::read(&path).map_err(|e| FetchError::Network(e.to_string()))?,
        None => {
            let bytes = fetch_bytes(agent, url, Duration::from_secs(120))?;
            let _ = crate::preview_cache::store(downloads, id, ext, &bytes);
            crate::preview_cache::prune(downloads, limits.mode, limits.max_bytes, limits.max_files);
            bytes
        }
    };
    decode(&bytes, Some(max_dim))
}

fn preview_loop(
    rx: Receiver<PreviewJob>,
    ev: SyncSender<Event>,
    gen: Arc<AtomicU64>,
    agent: ureq::Agent,
) {
    while let Ok(job) = rx.recv() {
        match job {
            PreviewJob::Preview {
                gen: job_gen,
                url,
                id,
                ext,
                downloads,
                max_dim,
                cache_mode,
                cache_max_bytes,
                cache_max_files,
            } => {
                if job_gen != gen.load(Ordering::Relaxed) {
                    continue;
                }
                let result = load_preview(
                    &agent,
                    &url,
                    &downloads,
                    &id,
                    &ext,
                    max_dim,
                    crate::preview_cache::Limits {
                        mode: cache_mode,
                        max_bytes: cache_max_bytes,
                        max_files: cache_max_files,
                    },
                );
                let _ = ev.send(Event::Preview {
                    gen: job_gen,
                    result,
                });
            }
        }
    }
}

fn download_loop(rx: Receiver<DownloadJob>, ev: SyncSender<Event>, agent: ureq::Agent) {
    while let Ok(job) = rx.recv() {
        match job {
            DownloadJob::Start {
                task,
                url,
                dir,
                filename,
                cache,
                cancel,
                expected,
            } => {
                if cancel.load(Ordering::Relaxed) {
                    let _ = ev.send(Event::DownloadDone {
                        task,
                        result: Err(DownloadError::Cancelled),
                    });
                    continue;
                }
                let request = download::Request {
                    url,
                    dir,
                    base_name: filename,
                    task_id: task,
                    cache,
                    cancel,
                    expected,
                };
                let result = download::run(&agent, &request, |done, total| {
                    let _ = ev.send(Event::DownloadProgress { task, done, total });
                });
                let _ = ev.send(Event::DownloadDone { task, result });
            }
        }
    }
}
