use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Color32, Rect, TextureHandle};

use crate::cache::{AccentCache, TextureCache};
use crate::download::DownloadError;
use crate::filename;
use crate::jobs::{Channels, DownloadJob, Event, HtmlJob, PreviewJob, ThumbJob};
use crate::preview_cache;
use crate::settings::Settings;
use crate::showcase;
use crate::tag_counts;
use crate::theme::{self, AccentState};
use crate::ui;
use crate::wallhaven::{
    self, build_q, Card, Filter, FilterKind, ResolutionFilter, WallpaperDetail,
};

pub const THUMB_BUDGET: usize = 24 * 1024 * 1024;
pub const SHOWCASE_BUDGET: usize = 256 * 1024 * 1024;

pub(crate) fn dbg_log(args: std::fmt::Arguments) {
    if std::env::var_os("JARWALLS_DEBUG").is_some() {
        eprintln!("{args}");
    }
}

macro_rules! dbg {
    ($($arg:tt)*) => { crate::app::dbg_log(format_args!($($arg)*)) };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchState {
    Idle,
    LoadingFirst,
    LoadingMore,
    ErrorFirst(String),
    ErrorMore(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Grid,
    Detail,
    Showcase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShowcaseLayout {
    Filmstrip,
    Grid,
}

pub struct ShowcaseState {
    pub files: Vec<showcase::Entry>,
    pub textures: TextureCache,
    pub accents: AccentCache,
    pub visible: HashSet<String>,
    pub inflight: HashSet<String>,
    pub failed: HashSet<String>,
    pub ctx_menu: Option<(String, egui::Pos2)>,
    pub ctx_confirm: Option<String>,
    pub hovered_key: Option<String>,

    pub layout: ShowcaseLayout,
    pub anim: f32,
    pub anim_from: ShowcaseLayout,
    pub pan_x: f32,
    pub pan_y: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub pan_x_from: f32,
    pub pan_y_from: f32,
    pub anchor: Option<usize>,
    pub grid_sel: Option<usize>,

    pub film_cell_w: f32,
    pub film_pad: f32,
    pub film_gap: f32,
    pub grid_cell_h: f32,
    pub grid_cols: usize,
    pub grid_pad: f32,
    pub grid_gap: f32,
    pub viewport: egui::Rect,
}

impl ShowcaseState {
    fn new(downloads: &std::path::Path) -> Self {
        Self {
            files: showcase::scan(downloads),
            textures: TextureCache::new(SHOWCASE_BUDGET),
            accents: AccentCache::new(4096),
            visible: HashSet::new(),
            inflight: HashSet::new(),
            failed: HashSet::new(),
            ctx_menu: None,
            ctx_confirm: None,
            hovered_key: None,
            layout: ShowcaseLayout::Filmstrip,
            anim: 1.0,
            anim_from: ShowcaseLayout::Filmstrip,
            pan_x: 0.0,
            pan_y: 0.0,
            target_x: 0.0,
            target_y: 0.0,
            pan_x_from: 0.0,
            pan_y_from: 0.0,
            anchor: None,
            grid_sel: None,
            film_cell_w: 200.0,
            film_pad: 16.0,
            film_gap: 12.0,
            grid_cell_h: 200.0,
            grid_cols: 4,
            grid_pad: 16.0,
            grid_gap: 12.0,
            viewport: egui::Rect::NOTHING,
        }
    }
}

#[derive(Clone)]
pub struct DetailState {
    pub card: Card,
    pub data: Option<WallpaperDetail>,
    pub loading: bool,
    pub error: Option<String>,
    pub preview: Option<TextureHandle>,
    pub preview_loading: bool,
    pub preview_error: Option<String>,
    pub preview_requested: bool,
    pub zoom: f32,
    pub pan: egui::Vec2,
    pub gen: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransitionPhase {
    Cover(f32),
    Hold,
    Reveal(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    pub phase: TransitionPhase,
}

#[derive(Debug, Clone)]
pub enum DownloadState {
    Queued,
    Active { done: u64, total: Option<u64> },
    Done(PathBuf),
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub task_id: u64,
    pub wallpaper_id: String,
    pub filename: String,
    pub dir: PathBuf,
    pub state: DownloadState,
    pub cancel: Arc<AtomicBool>,
    pub meta: Option<showcase::Metadata>,
}

pub struct App {
    pub egui_ctx: egui::Context,
    pub ch: Channels,
    pub meter: Arc<Mutex<crate::jobs::RequestMeter>>,
    pub cache: TextureCache,
    pub accents: AccentCache,
    pub settings: Settings,
    pub settings_warning: Option<String>,
    pub accent_state: AccentState,

    pub filters: Vec<Filter>,
    pub resolution: Option<ResolutionFilter>,
    pub random_mode: bool,
    pub search_text: String,
    pub last_search_text: String,
    pub search_rect: Option<Rect>,
    pub res_button_rect: Option<Rect>,

    pub suggestions: Vec<crate::wallhaven::TagSuggestion>,
    pub suggestions_open: bool,
    pub suggestion_index: usize,
    pub suggestion_seq: u64,
    pub suggestion_inflight: bool,
    pub suggestion_pending: bool,
    pub suggestion_due: Option<Instant>,

    pub search_gen: u64,
    pub cards: Vec<Card>,
    pub total: u64,
    pub has_next: bool,
    pub next_page: u32,
    pub search_state: SearchState,
    pub html_inflight: bool,
    pub html_pending: Option<HtmlJob>,

    pub res_popover_open: bool,
    pub custom_w: String,
    pub custom_h: String,
    pub custom_exact: bool,
    pub custom_error: Option<String>,

    pub grid_scroll: f32,
    pub grid_reset_pending: bool,
    pub grid_sel: Option<usize>,
    pub grid_cols: usize,
    pub grid_row_h: f32,
    pub grid_viewport_h: f32,
    pub search_focused: bool,
    pub focus_search_requested: bool,
    pub hovered_card: Option<String>,
    pub thumb_inflight: HashSet<String>,
    pub thumb_failed: HashSet<String>,
    pub visible_now: HashSet<String>,
    pub want_next_page: bool,

    pub view: View,
    pub detail: Option<DetailState>,
    pub detail_gen_counter: u64,
    pub transition: Option<Transition>,
    pub showcase: Option<ShowcaseState>,

    pub tasks: Vec<DownloadTask>,
    pub next_task_id: u64,

    pub tag_counts: HashMap<String, u64>,
    pub tag_count_store: tag_counts::Store,
    pub tag_count_queue: VecDeque<(String, String)>,
    pub tag_count_active: Option<String>,

    pub logo_tex: Option<TextureHandle>,
    pub logo_tex_bright: Option<TextureHandle>,

    pub toasts: VecDeque<(String, Instant)>,

    pub settings_open: bool,
    pub help_open: bool,
    pub settings_path: String,
    pub settings_error: Option<String>,
    pub settings_missing: bool,
    pub cache_max_mib: String,
    pub cache_max_files_str: String,
    pub picker_pending: bool,

    pub last_frame: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install(&cc.egui_ctx);
        install_fonts(&cc.egui_ctx);

        let (settings, settings_warning) = Settings::load();
        let ch = crate::jobs::start();
        let meter = ch.meter.clone();
        let settings_path = settings.download_dir.display().to_string();
        let cache_max_mib = format!("{}", settings.cache_max_bytes / (1024 * 1024));
        let cache_max_files_str = settings.cache_max_files.to_string();
        let tag_count_store = tag_counts::load(&settings.download_dir);
        let mut tag_counts = HashMap::new();
        let now_secs = showcase::now_secs();
        for id in tag_count_store.counts.keys() {
            if let Some(count) = tag_count_store.fresh_count(id, now_secs) {
                tag_counts.insert(id.clone(), count);
            }
        }
        let logo_tex = load_logo_texture(
            &cc.egui_ctx,
            "logo-dark",
            include_bytes!("../assets/logo/iler_RETRIEVE_dark.png"),
        );
        let logo_tex_bright = load_logo_texture(
            &cc.egui_ctx,
            "logo-bright",
            include_bytes!("../assets/logo/iler_RETRIEVE_bright.png"),
        );

        let mut app = Self {
            egui_ctx: cc.egui_ctx.clone(),
            ch,
            meter,
            cache: TextureCache::new(THUMB_BUDGET),
            accents: AccentCache::new(4096),
            settings,
            settings_warning,
            accent_state: AccentState::new(),
            filters: Vec::new(),
            resolution: None,
            random_mode: false,
            search_text: String::new(),
            last_search_text: String::new(),
            search_rect: None,
            res_button_rect: None,
            suggestions: Vec::new(),
            suggestions_open: false,
            suggestion_index: 0,
            suggestion_seq: 0,
            suggestion_inflight: false,
            suggestion_pending: false,
            suggestion_due: None,
            search_gen: 0,
            cards: Vec::new(),
            total: 0,
            has_next: false,
            next_page: 2,
            search_state: SearchState::LoadingFirst,
            html_inflight: false,
            html_pending: None,
            res_popover_open: false,
            custom_w: String::new(),
            custom_h: String::new(),
            custom_exact: false,
            custom_error: None,
            grid_scroll: 0.0,
            grid_reset_pending: false,
            grid_sel: None,
            grid_cols: 4,
            grid_row_h: 0.0,
            grid_viewport_h: 0.0,
            search_focused: false,
            focus_search_requested: false,
            hovered_card: None,
            thumb_inflight: HashSet::new(),
            thumb_failed: HashSet::new(),
            visible_now: HashSet::new(),
            want_next_page: false,
            view: View::Grid,
            detail: None,
            detail_gen_counter: 0,
            transition: None,
            showcase: None,
            tasks: Vec::new(),
            next_task_id: 1,
            tag_counts,
            tag_count_store,
            tag_count_queue: VecDeque::new(),
            tag_count_active: None,
            logo_tex,
            logo_tex_bright,
            toasts: VecDeque::new(),
            settings_open: false,
            help_open: false,
            settings_path,
            settings_error: None,
            settings_missing: false,
            cache_max_mib,
            cache_max_files_str,
            picker_pending: false,
            last_frame: Instant::now(),
        };
        app.start_new_search();
        app
    }

    pub fn accent(&self) -> Color32 {
        self.accent_state.color()
    }

    pub fn request_status(&self) -> (u32, u32, u64) {
        self.meter
            .lock()
            .map(|m| m.status(crate::jobs::REQUEST_WINDOW))
            .unwrap_or((0, crate::jobs::REQUEST_CAP, 0))
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toasts.push_back((msg.into(), Instant::now()));
        while self.toasts.len() > 4 {
            self.toasts.pop_front();
        }
    }

    pub fn copy(&mut self, text: &str) {
        self.egui_ctx.copy_text(text.to_string());
        self.toast("copied");
    }

    pub fn accept_search_input(&mut self) {
        let text = self.search_text.trim().to_string();
        if text.is_empty() {
            return;
        }
        dbg!(
            "accept: text={text} open={} idx={}/{}",
            self.suggestions_open,
            self.suggestion_index,
            self.suggestions.len()
        );
        if self.suggestions_open && self.suggestion_index < self.suggestions.len() {
            let name = self.suggestions[self.suggestion_index].name.clone();
            self.add_filter(Filter {
                kind: FilterKind::Tag,
                value: name,
                exclude: false,
            });
        } else {
            let (exclude, rest) = match text.strip_prefix('-') {
                Some(r) => (true, r.trim().to_string()),
                None => (false, text.clone()),
            };
            if rest.is_empty() {
                return;
            }
            let has_star = rest.contains('*');
            let has_whitespace = rest.chars().any(|c| c.is_whitespace());
            if has_star && !has_whitespace {
                if rest.contains('"') || rest.chars().any(|c| c.is_control()) {
                    self.toast("wildcard cannot contain quotes or control characters");
                    return;
                }
                self.add_filter(Filter {
                    kind: FilterKind::Wildcard,
                    value: rest,
                    exclude,
                });
            } else {
                self.add_filter(Filter {
                    kind: FilterKind::Tag,
                    value: rest,
                    exclude,
                });
            }
        }
        self.search_text.clear();
        self.suggestions.clear();
        self.suggestions_open = false;
    }

    pub fn add_filter(&mut self, filter: Filter) {
        if let Some(existing) = self.filters.iter_mut().find(|e| e.same_name(&filter)) {
            if existing.exclude != filter.exclude {
                existing.exclude = filter.exclude;
                self.start_new_search();
            }
            return;
        }
        self.filters.push(filter);
        self.start_new_search();
    }

    pub fn remove_filter(&mut self, index: usize) {
        if index < self.filters.len() {
            self.filters.remove(index);
            self.start_new_search();
        }
    }

    pub fn toggle_filter(&mut self, index: usize) {
        if let Some(filter) = self.filters.get_mut(index) {
            filter.exclude = !filter.exclude;
            self.start_new_search();
        }
    }

    pub fn set_resolution(&mut self, resolution: Option<ResolutionFilter>) {
        self.resolution = resolution;
        self.start_new_search();
    }

    pub fn start_new_search(&mut self) {
        self.search_gen += 1;
        self.search_state = SearchState::LoadingFirst;
        self.grid_reset_pending = true;
        self.has_next = false;
        let gen = self.search_gen;
        let q = build_q(&self.filters);
        let resolution = self.resolution;
        let random = self.random_mode;
        dbg!(
            "search start: gen={gen} q={q} random={random} filters={}",
            self.filters.len()
        );
        self.submit_html(HtmlJob::Search {
            gen,
            page: 1,
            q,
            resolution,
            random,
        });
    }

    pub fn retry_search(&mut self) {
        match self.search_state.clone() {
            SearchState::ErrorFirst(_) => self.start_new_search(),
            SearchState::ErrorMore(_) => {
                self.search_state = SearchState::LoadingMore;
                let gen = self.search_gen;
                let q = build_q(&self.filters);
                let resolution = self.resolution;
                let random = self.random_mode;
                let page = self.next_page.saturating_sub(1).max(1);
                self.submit_html(HtmlJob::Search {
                    gen,
                    page,
                    q,
                    resolution,
                    random,
                });
            }
            _ => {}
        }
    }

    pub fn request_next_page(&mut self) {
        if !self.has_next {
            return;
        }
        if matches!(self.search_state, SearchState::Idle) {
            self.search_state = SearchState::LoadingMore;
            let gen = self.search_gen;
            let q = build_q(&self.filters);
            let resolution = self.resolution;
            let random = self.random_mode;
            let page = self.next_page;
            self.submit_html(HtmlJob::Search {
                gen,
                page,
                q,
                resolution,
                random,
            });
        }
    }

    pub fn open_detail(&mut self, card: Card) {
        self.detail_gen_counter += 1;
        let gen = self.detail_gen_counter;
        self.ch.detail_gen.store(gen, Ordering::Relaxed);
        self.visible_now.clear();
        self.view = View::Detail;
        self.detail = Some(DetailState {
            card: card.clone(),
            data: None,
            loading: true,
            error: None,
            preview: None,
            preview_loading: true,
            preview_error: None,
            preview_requested: false,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            gen,
        });
        self.transition = Some(Transition {
            phase: TransitionPhase::Cover(0.0),
        });
        self.submit_html(HtmlJob::Detail { gen, card });
    }

    pub fn close_detail(&mut self) {
        self.detail_gen_counter += 1;
        self.ch
            .detail_gen
            .store(self.detail_gen_counter, Ordering::Relaxed);
        self.detail = None;
        self.transition = None;
        self.view = View::Grid;
    }

    pub fn retry_detail(&mut self) {
        let Some(detail) = self.detail.as_mut() else {
            return;
        };
        detail.loading = true;
        detail.error = None;
        let card = detail.card.clone();
        let gen = detail.gen;
        self.submit_html(HtmlJob::Detail { gen, card });
    }

    pub fn refresh_wallpaper(&mut self) {
        let Some(detail) = self.detail.as_ref() else {
            return;
        };
        let Some(data) = detail.data.as_ref() else {
            return;
        };
        let id = data.id.clone();
        let url = data.original_url.clone();
        let ext = wallhaven::extension_from_url(&url);
        let gen = detail.gen;
        preview_cache::remove_entry(&self.settings.download_dir, &id);
        if let Some(detail) = self.detail.as_mut() {
            detail.preview_requested = false;
            detail.preview = None;
            detail.preview_loading = true;
            detail.preview_error = None;
        }
        self.send_preview(gen, url, id, ext);
        self.toast("refreshing preview");
    }

    fn preview_max_dim(&self) -> u32 {
        let monitor = self
            .egui_ctx
            .input(|i| i.viewport().monitor_size)
            .map(|s| s.x.max(s.y))
            .unwrap_or(1920.0);
        ((monitor * 2.0).round() as u32).clamp(2048, 4096)
    }

    fn send_preview(&mut self, gen: u64, url: String, id: String, ext: String) {
        let downloads = self.settings.download_dir.clone();
        let max_dim = self.preview_max_dim();
        let cache_mode = self.settings.cache_mode;
        let cache_max_bytes = self.settings.cache_max_bytes;
        let cache_max_files = self.settings.cache_max_files;
        let _ = self.ch.preview.try_send(PreviewJob::Preview {
            gen,
            url,
            id,
            ext,
            downloads,
            max_dim,
            cache_mode,
            cache_max_bytes,
            cache_max_files,
        });
    }

    fn queue_tag_counts(&mut self, tags: &[crate::wallhaven::Tag]) {
        let now = showcase::now_secs();
        for tag in tags {
            if self.tag_counts.contains_key(&tag.id)
                || self.tag_count_store.fresh_count(&tag.id, now).is_some()
                || self.tag_count_queue.iter().any(|(id, _)| id == &tag.id)
            {
                continue;
            }
            self.tag_count_queue
                .push_back((tag.id.clone(), tag.name.clone()));
        }
    }

    fn dispatch_tag_counts(&mut self) {
        if self.tag_count_active.is_some() {
            return;
        }
        let Some((id, name)) = self.tag_count_queue.pop_front() else {
            return;
        };
        self.tag_count_active = Some(id.clone());
        self.submit_html(HtmlJob::TagCount { id, name });
    }

    pub fn clear_cache(&mut self) {
        match preview_cache::clear(&self.settings.download_dir) {
            Ok(()) => self.toast("cache cleared"),
            Err(e) => self.toast(format!("cache clear failed: {e}")),
        }
    }

    pub fn cache_usage(&self) -> (u64, u64) {
        preview_cache::usage(&self.settings.download_dir)
    }

    pub fn open_settings(&mut self) {
        self.settings_path = self.settings.download_dir.display().to_string();
        self.cache_max_mib = format!("{}", self.settings.cache_max_bytes / (1024 * 1024));
        self.cache_max_files_str = self.settings.cache_max_files.to_string();
        self.settings_error = None;
        self.settings_missing = false;
        self.settings_open = true;
    }

    pub fn logo_texture(&self, hovered: bool) -> Option<TextureHandle> {
        if hovered {
            self.logo_tex_bright.clone()
        } else {
            self.logo_tex.clone()
        }
    }

    pub fn preview_ready(&self) -> bool {
        self.detail
            .as_ref()
            .map(|d| d.preview.is_some() || d.preview_error.is_some())
            .unwrap_or(false)
    }

    pub fn advance_transition(&mut self, dt: f32) {
        let ready = self.preview_ready();
        let Some(transition) = self.transition.as_mut() else {
            return;
        };
        match &mut transition.phase {
            TransitionPhase::Cover(p) => {
                *p += dt / 0.28;
                if *p >= 1.0 {
                    transition.phase = if ready {
                        TransitionPhase::Reveal(0.0)
                    } else {
                        TransitionPhase::Hold
                    };
                }
            }
            TransitionPhase::Hold => {
                if ready {
                    transition.phase = TransitionPhase::Reveal(0.0);
                }
            }
            TransitionPhase::Reveal(p) => {
                *p += dt / 0.2;
            }
        }
        if let TransitionPhase::Reveal(p) = &transition.phase {
            if *p >= 1.0 {
                self.transition = None;
            }
        }
    }

    pub fn zoom_step(&mut self, factor: f32) {
        let Some(detail) = self.detail.as_mut() else {
            return;
        };
        detail.zoom = (detail.zoom * factor).clamp(1.0, 8.0);
        if detail.zoom <= 1.001 {
            detail.zoom = 1.0;
            detail.pan = egui::Vec2::ZERO;
        }
    }

    pub fn reset_zoom(&mut self) {
        if let Some(detail) = self.detail.as_mut() {
            detail.zoom = 1.0;
            detail.pan = egui::Vec2::ZERO;
        }
    }

    pub fn pan_by(&mut self, delta: egui::Vec2) {
        let Some(detail) = self.detail.as_mut() else {
            return;
        };
        if detail.zoom > 1.0 {
            detail.pan += delta;
        }
    }

    fn move_grid_sel(&mut self, dx: i32, dy: i32) {
        if self.cards.is_empty() {
            return;
        }
        let cols = self.grid_cols.max(1) as i32;
        let current = self.grid_sel.unwrap_or(0) as i32;
        let moved = current + dx + dy * cols;
        let clamped = moved.clamp(0, self.cards.len() as i32 - 1);
        self.grid_sel = Some(clamped as usize);
        self.scroll_to_selection();
    }

    fn scroll_to_selection(&mut self) {
        let Some(idx) = self.grid_sel else {
            return;
        };
        if self.grid_cols == 0 || self.grid_row_h <= 0.0 {
            return;
        }
        let row = (idx / self.grid_cols) as f32;
        let view = self.grid_viewport_h.max(200.0);
        let row_center = row * self.grid_row_h + self.grid_row_h / 2.0;
        let target = row_center - view / 2.0;
        self.grid_scroll = target.max(0.0);
    }

    pub fn open_showcase(&mut self) {
        self.view = View::Showcase;
        self.showcase = Some(ShowcaseState::new(&self.settings.download_dir));
    }

    pub fn close_showcase(&mut self) {
        self.view = View::Grid;
        self.showcase = None;
    }

    pub fn rescan_showcase(&mut self) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        s.files = showcase::scan(&self.settings.download_dir);
        s.pan_x = 0.0;
        s.pan_y = 0.0;
        s.target_x = 0.0;
        s.target_y = 0.0;
        s.anchor = None;
        s.grid_sel = None;
        s.anim = 1.0;
        s.failed.clear();
        s.visible.clear();
        self.toast("rescanned");
    }

    fn showcase_target_film(&mut self, index: usize) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let index = index.min(s.files.len().saturating_sub(1));
        let center = s.film_pad + index as f32 * (s.film_cell_w + s.film_gap) + s.film_cell_w / 2.0;
        let vw = s.viewport.width();
        let total =
            s.film_pad * 2.0 + s.files.len() as f32 * (s.film_cell_w + s.film_gap) - s.film_gap;
        let target = vw / 2.0 - center;
        let min = -(total - vw).max(0.0);
        s.target_x = target.clamp(min, 0.0);
        s.anchor = Some(index);
    }

    fn showcase_target_grid(&mut self, index: usize) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let index = index.min(s.files.len().saturating_sub(1));
        let cols = s.grid_cols.max(1);
        let row = index / cols;
        let cell_h = s.grid_cell_h;
        let center = s.grid_pad + row as f32 * (cell_h + s.grid_gap) + cell_h / 2.0;
        let vh = s.viewport.height();
        let rows = s.files.len().div_ceil(cols);
        let total = s.grid_pad * 2.0 + rows as f32 * (cell_h + s.grid_gap) - s.grid_gap;
        let target = vh / 2.0 - center;
        let min = -(total - vh).max(0.0);
        s.target_y = target.clamp(min, 0.0);
        s.grid_sel = Some(index);
    }

    pub fn toggle_showcase_layout(&mut self) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let next = match s.layout {
            ShowcaseLayout::Filmstrip => ShowcaseLayout::Grid,
            ShowcaseLayout::Grid => ShowcaseLayout::Filmstrip,
        };
        s.anim_from = s.layout;
        s.pan_x_from = s.pan_x;
        s.pan_y_from = s.pan_y;
        s.layout = next;
        s.anim = 0.0;
        let carry = match next {
            ShowcaseLayout::Grid => s.anchor.or(s.grid_sel),
            ShowcaseLayout::Filmstrip => s.grid_sel.or(s.anchor),
        };
        if let Some(index) = carry {
            match next {
                ShowcaseLayout::Grid => self.showcase_target_grid(index),
                ShowcaseLayout::Filmstrip => self.showcase_target_film(index),
            }
        }
    }

    pub fn showcase_pan_left(&mut self) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let anchor = s.anchor.unwrap_or(0).saturating_sub(1);
        self.showcase_target_film(anchor);
    }

    pub fn showcase_pan_right(&mut self) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let max = s.files.len().saturating_sub(1);
        let anchor = s.anchor.map(|a| (a + 1).min(max)).unwrap_or(0);
        self.showcase_target_film(anchor);
    }

    pub fn showcase_jump(&mut self, to_end: bool) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let max = s.files.len().saturating_sub(1);
        let index = if to_end { max } else { 0 };
        match self.showcase.as_ref().map(|s| s.layout) {
            Some(ShowcaseLayout::Filmstrip) => self.showcase_target_film(index),
            Some(ShowcaseLayout::Grid) => self.showcase_target_grid(index),
            None => {}
        }
    }

    pub fn showcase_move_grid(&mut self, dx: i32, dy: i32) {
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let cols = s.grid_cols.max(1) as i32;
        let current = s.grid_sel.unwrap_or(0) as i32;
        let max = s.files.len().saturating_sub(1) as i32;
        let index = (current + dx + dy * cols).clamp(0, max);
        self.showcase_target_grid(index as usize);
    }

    pub fn showcase_entry(&self, key: &str) -> Option<showcase::Entry> {
        self.showcase
            .as_ref()
            .and_then(|s| s.files.iter().find(|f| f.name == key))
            .cloned()
    }

    pub fn showcase_remove(&mut self, key: &str) {
        if let Some(entry) = self.showcase_entry(key) {
            let _ = std::fs::remove_file(&entry.path);
            let _ = showcase::remove_entry(&self.settings.download_dir, &entry.name);
        }
        if let Some(s) = self.showcase.as_mut() {
            s.files.retain(|f| f.name != key);
            s.visible.remove(key);
            s.ctx_menu = None;
            s.ctx_confirm = None;
        }
        self.toast("removed");
    }

    pub fn showcase_open_file(&mut self, key: &str) {
        if let Some(entry) = self.showcase_entry(key) {
            if let Err(e) = open::that_detached(&entry.path) {
                self.toast(format!("cannot open file: {e}"));
            }
        }
    }

    pub fn showcase_open_folder(&mut self) {
        if let Err(e) = open::that_detached(&self.settings.download_dir) {
            self.toast(format!("cannot open folder: {e}"));
        }
    }

    pub fn showcase_view_source(&mut self, key: &str) {
        let url = self
            .showcase_entry(key)
            .and_then(|e| e.meta)
            .map(|m| m.page_url);
        if let Some(url) = url {
            if let Err(e) = open::that_detached(&url) {
                self.toast(format!("cannot open source: {e}"));
            }
        } else {
            self.toast("no source recorded for this file");
        }
    }

    fn sync_showcase(&mut self) {
        let max_dim = self.preview_max_dim();
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        let slots = 4usize.saturating_sub(s.inflight.len());
        if slots == 0 {
            s.textures.set_pinned(&s.visible);
            return;
        }
        let mut candidates: Vec<(String, PathBuf)> = Vec::new();
        for key in &s.visible {
            if s.inflight.contains(key) || s.failed.contains(key) {
                continue;
            }
            if s.textures.get(key).is_some() {
                continue;
            }
            if let Some(entry) = s.files.iter().find(|f| &f.name == key) {
                candidates.push((entry.name.clone(), entry.path.clone()));
            }
        }
        for (key, path) in candidates.into_iter().take(slots) {
            s.inflight.insert(key.clone());
            let _ = self
                .ch
                .thumb
                .try_send(ThumbJob::Showcase { key, path, max_dim });
        }
        s.textures.set_pinned(&s.visible);
    }

    fn advance_showcase_anim(&mut self, dt: f32) {
        let pointer_down = self.egui_ctx.input(|i| i.pointer.primary_down());
        let Some(s) = self.showcase.as_mut() else {
            return;
        };
        if s.anim < 1.0 {
            s.anim = (s.anim + dt / 0.3).min(1.0);
        }
        if pointer_down {
            return;
        }
        let step = (dt / 0.12).min(1.0);
        let dx = s.target_x - s.pan_x;
        s.pan_x += dx * step;
        if dx.abs() < 0.5 {
            s.pan_x = s.target_x;
        }
        let dy = s.target_y - s.pan_y;
        s.pan_y += dy * step;
        if dy.abs() < 0.5 {
            s.pan_y = s.target_y;
        }
    }

    pub fn showcase_animating(&self) -> bool {
        self.showcase
            .as_ref()
            .map(|s| {
                s.anim < 1.0
                    || (s.pan_x - s.target_x).abs() > 0.5
                    || (s.pan_y - s.target_y).abs() > 0.5
            })
            .unwrap_or(false)
    }

    pub fn retry_thumb(&mut self, id: String) {
        self.thumb_failed.remove(&id);
    }

    pub fn detail_card_id(&self) -> Option<String> {
        self.detail.as_ref().map(|d| d.card.id.clone())
    }

    pub fn detail_preview_texture(&self) -> Option<TextureHandle> {
        self.detail.as_ref().and_then(|d| d.preview.clone())
    }

    pub fn detail_thumb_texture(&mut self) -> Option<TextureHandle> {
        let id = self.detail.as_ref().map(|d| d.card.id.clone())?;
        self.cache.get(&id)
    }

    pub fn planned_filename(&self, data: &WallpaperDetail) -> String {
        let ext = wallhaven::extension_from_url(&data.original_url);
        filename::planned_filename(
            &data.tags,
            &self.tag_counts,
            &format!("wallhaven_{}", data.id),
            &ext,
        )
    }

    pub fn start_download(&mut self) {
        let Some(detail) = self.detail.as_ref() else {
            return;
        };
        let Some(data) = detail.data.as_ref() else {
            return;
        };
        let already_running = self.tasks.iter().any(|t| {
            t.wallpaper_id == data.id
                && matches!(
                    t.state,
                    DownloadState::Queued | DownloadState::Active { .. }
                )
        });
        if already_running {
            return;
        }
        let filename = self.planned_filename(data);
        let task_id = self.next_task_id;
        self.next_task_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        let cache = preview_cache::find_cached(&self.settings.download_dir, &data.id);
        let meta = showcase::Metadata {
            wallpaper_id: data.id.clone(),
            page_url: format!("https://wallhaven.cc/w/{}", data.id),
            artist: filename::artist_from_tags(&data.tags).unwrap_or_default(),
            tags: data.tags.iter().map(|t| t.name.clone()).collect(),
            uploaded: data.uploaded.clone(),
            saved_at: showcase::now_secs(),
        };
        self.tasks.push(DownloadTask {
            task_id,
            wallpaper_id: data.id.clone(),
            filename: filename.clone(),
            dir: self.settings.download_dir.clone(),
            state: DownloadState::Queued,
            cancel: cancel.clone(),
            meta: Some(meta),
        });
        let _ = self.ch.download.try_send(DownloadJob::Start {
            task: task_id,
            url: data.original_url.clone(),
            dir: self.settings.download_dir.clone(),
            filename,
            cache,
            cancel,
            expected: None,
        });
    }

    pub fn cancel_task(&mut self, task_id: u64) {
        if let Some(task) = self.tasks.iter_mut().find(|t| t.task_id == task_id) {
            if matches!(
                task.state,
                DownloadState::Queued | DownloadState::Active { .. }
            ) {
                task.cancel.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn start_folder_picker(&mut self) {
        if self.picker_pending {
            return;
        }
        self.picker_pending = true;
        let tx = self.ch.ev_tx.clone();
        std::thread::spawn(move || {
            let path = crate::settings::pick_folder();
            let _ = tx.send(Event::FolderPicked { path });
        });
    }

    fn submit_html(&mut self, job: HtmlJob) {
        if self.html_inflight {
            self.html_pending = Some(match self.html_pending.take() {
                Some(prev) if html_priority(&prev) >= html_priority(&job) => prev,
                _ => job,
            });
        } else {
            let _ = self.ch.html.try_send(job);
            self.html_inflight = true;
        }
    }

    fn suggestion_tick(&mut self, now: Instant) {
        let text = self.search_text.trim().to_string();
        if text != self.last_search_text {
            self.last_search_text = text.clone();
            self.suggestion_seq += 1;
            self.suggestions.clear();
            self.suggestions_open = false;
            self.suggestion_due = if text.len() >= 2 {
                Some(now + Duration::from_millis(250))
            } else {
                None
            };
            self.suggestion_pending = false;
        }
        if let Some(due) = self.suggestion_due {
            if now >= due {
                self.suggestion_due = None;
                if self.suggestion_inflight {
                    self.suggestion_pending = true;
                } else if !text.is_empty() {
                    self.dispatch_lookup(text);
                }
            }
        } else if self.suggestion_pending && !self.suggestion_inflight && !text.is_empty() {
            self.suggestion_pending = false;
            self.dispatch_lookup(text);
        }
    }

    fn dispatch_lookup(&mut self, term: String) {
        self.suggestion_inflight = true;
        self.suggestion_seq += 1;
        let seq = self.suggestion_seq;
        dbg!("lookup dispatch: seq={seq} term={term}");
        self.submit_html(HtmlJob::TagLookup { seq, term });
    }

    fn drain_events(&mut self, ctx: &egui::Context) {
        let mut html_done = false;
        while let Ok(event) = self.ch.events.try_recv() {
            match event {
                Event::Search { gen, page, result } => {
                    html_done = true;
                    dbg!(
                        "search event: gen={gen} page={page} cur={} ok={}",
                        self.search_gen,
                        result.is_ok()
                    );
                    if gen != self.search_gen {
                        continue;
                    }
                    match result {
                        Ok(page_data) => {
                            if page == 1 {
                                self.cards = page_data.cards;
                                self.total = page_data.total;
                                self.has_next = page_data.has_next;
                                self.next_page = 2;
                                self.search_state = SearchState::Idle;
                                self.grid_sel = None;
                            } else {
                                let mut seen: HashSet<String> =
                                    self.cards.iter().map(|c| c.id.clone()).collect();
                                for card in page_data.cards {
                                    if seen.insert(card.id.clone()) {
                                        self.cards.push(card);
                                    }
                                }
                                self.has_next = page_data.has_next;
                                self.next_page = page + 1;
                                self.search_state = SearchState::Idle;
                            }
                        }
                        Err(e) => {
                            if page == 1 {
                                self.search_state = SearchState::ErrorFirst(e.to_string());
                                self.cards.clear();
                                self.has_next = false;
                            } else {
                                self.search_state = SearchState::ErrorMore(e.to_string());
                            }
                        }
                    }
                }
                Event::Detail { gen, result } => {
                    html_done = true;
                    let Some(detail) = self.detail.as_mut() else {
                        continue;
                    };
                    if gen != detail.gen {
                        continue;
                    }
                    detail.loading = false;
                    match result {
                        Ok(data) => {
                            let tags = data.tags.clone();
                            let mut preview_req: Option<(u64, String, String, String)> = None;
                            {
                                let detail = self.detail.as_mut().unwrap();
                                detail.data = Some(data);
                                let needs_preview = detail.preview.is_none()
                                    && (!detail.preview_requested
                                        || detail.preview_error.is_some());
                                if needs_preview {
                                    detail.preview_requested = true;
                                    detail.preview_error = None;
                                    detail.preview_loading = true;
                                    let d = detail.data.as_ref().unwrap();
                                    preview_req = Some((
                                        detail.gen,
                                        d.original_url.clone(),
                                        d.id.clone(),
                                        wallhaven::extension_from_url(&d.original_url),
                                    ));
                                }
                            }
                            self.queue_tag_counts(&tags);
                            if let Some((gen, url, id, ext)) = preview_req {
                                self.send_preview(gen, url, id, ext);
                            }
                        }
                        Err(e) => detail.error = Some(e.to_string()),
                    }
                }
                Event::Tags { seq, term, result } => {
                    html_done = true;
                    self.suggestion_inflight = false;
                    dbg!(
                        "tags event: seq={seq} cur={} term={term} err={}",
                        self.suggestion_seq,
                        result.is_err()
                    );
                    if seq != self.suggestion_seq {
                        continue;
                    }
                    if term != self.search_text.trim() {
                        continue;
                    }
                    match result {
                        Ok(mut tags) => {
                            tags.truncate(8);
                            self.suggestions = tags;
                            self.suggestions_open = !self.suggestions.is_empty();
                            self.suggestion_index = 0;
                        }
                        Err(_) => {
                            self.suggestions.clear();
                            self.suggestions_open = false;
                        }
                    }
                }
                Event::TagCount { id, result } => {
                    html_done = true;
                    self.tag_count_active = None;
                    if let Ok(Some(count)) = result {
                        let now = showcase::now_secs();
                        self.tag_counts.insert(id.clone(), count);
                        self.tag_count_store.insert(id.clone(), count, now);
                        let _ =
                            tag_counts::save(&self.settings.download_dir, &self.tag_count_store);
                    }
                }
                Event::Thumb { id, result } => {
                    self.thumb_inflight.remove(&id);
                    match result {
                        Ok(decoded) => {
                            let still_visible = self.ch.visible.lock().unwrap().contains(&id);
                            if !still_visible {
                                continue;
                            }
                            let bytes = decoded.size[0] * decoded.size[1] * 4;
                            let texture = ctx.load_texture(
                                format!("thumb:{id}"),
                                rgba_to_color_image(decoded.size, decoded.rgba),
                                egui::TextureOptions::NEAREST,
                            );
                            self.cache.insert(id.clone(), texture, bytes);
                            self.accents.insert(id, decoded.accent);
                        }
                        Err(_) => {
                            self.thumb_failed.insert(id);
                        }
                    }
                }
                Event::ThumbSkipped { id } => {
                    self.thumb_inflight.remove(&id);
                }
                Event::Showcase { key, result } => {
                    let Some(s) = self.showcase.as_mut() else {
                        continue;
                    };
                    s.inflight.remove(&key);
                    match result {
                        Ok(decoded) => {
                            if !s.visible.contains(&key) {
                                continue;
                            }
                            let bytes = decoded.size[0] * decoded.size[1] * 4;
                            let texture = ctx.load_texture(
                                format!("showcase:{key}"),
                                rgba_to_color_image(decoded.size, decoded.rgba),
                                egui::TextureOptions::LINEAR,
                            );
                            s.textures.insert(key.clone(), texture, bytes);
                            s.accents.insert(key, decoded.accent);
                        }
                        Err(_) => {
                            s.failed.insert(key);
                        }
                    }
                }
                Event::Preview { gen, result } => {
                    let Some(detail) = self.detail.as_mut() else {
                        continue;
                    };
                    if gen != detail.gen {
                        continue;
                    }
                    detail.preview_loading = false;
                    match result {
                        Ok(decoded) => {
                            let texture = ctx.load_texture(
                                format!("preview:{}", detail.card.id),
                                rgba_to_color_image(decoded.size, decoded.rgba),
                                egui::TextureOptions::LINEAR,
                            );
                            detail.preview = Some(texture);
                            self.accents.insert(detail.card.id.clone(), decoded.accent);
                        }
                        Err(e) => detail.preview_error = Some(e.to_string()),
                    }
                }
                Event::DownloadProgress { task, done, total } => {
                    if let Some(t) = self.tasks.iter_mut().find(|t| t.task_id == task) {
                        t.state = DownloadState::Active { done, total };
                    }
                }
                Event::DownloadDone { task, result } => {
                    let meta_write = if let Ok(path) = &result {
                        self.tasks.iter().find(|t| t.task_id == task).and_then(|t| {
                            let name = path.file_name()?.to_string_lossy().to_string();
                            t.meta.clone().map(|meta| (name, meta))
                        })
                    } else {
                        None
                    };
                    let outcome: (DownloadState, Option<String>) = match result {
                        Ok(path) => (
                            DownloadState::Done(path.clone()),
                            Some(format!("saved {}", path.display())),
                        ),
                        Err(DownloadError::Cancelled) => (
                            DownloadState::Cancelled,
                            Some("download cancelled".to_string()),
                        ),
                        Err(e) => (
                            DownloadState::Failed(e.to_string()),
                            Some(format!("download failed: {e}")),
                        ),
                    };
                    if let Some(t) = self.tasks.iter_mut().find(|t| t.task_id == task) {
                        t.state = outcome.0;
                    }
                    if let Some(msg) = outcome.1 {
                        self.toast(msg);
                    }
                    if let Some((name, meta)) = meta_write {
                        let _ = showcase::add_entry(&self.settings.download_dir, &name, meta);
                    }
                }
                Event::FolderPicked { path } => {
                    self.picker_pending = false;
                    if let Some(path) = path {
                        self.settings_path = path.display().to_string();
                    }
                }
            }
        }
        if html_done {
            self.html_inflight = false;
            if let Some(job) = self.html_pending.take() {
                let _ = self.ch.html.try_send(job);
                self.html_inflight = true;
            }
        }
    }

    fn update_accent_target(&mut self) {
        let target = if let Some(detail) = &self.detail {
            self.accents.get(&detail.card.id)
        } else if let Some(hovered) = &self.hovered_card {
            self.accents.get(hovered)
        } else if let Some(color) = self
            .showcase
            .as_ref()
            .and_then(|s| s.hovered_key.as_deref().and_then(|key| s.accents.get(key)))
        {
            Some(color)
        } else {
            self.grid_sel
                .and_then(|i| self.cards.get(i))
                .and_then(|c| self.accents.get(&c.id))
        };
        self.accent_state
            .set_target(target.unwrap_or(theme::ACCENT_FALLBACK));
    }

    fn sync_thumbnails(&mut self) {
        let visible = self.visible_now.clone();
        *self.ch.visible.lock().unwrap() = visible.clone();

        let slots = 4usize.saturating_sub(self.thumb_inflight.len());
        if slots == 0 {
            self.cache.set_pinned(&visible);
            return;
        }
        let mut dispatched = 0usize;
        for id in &visible {
            if dispatched >= slots {
                break;
            }
            if self.thumb_inflight.contains(id)
                || self.thumb_failed.contains(id)
                || self.cache.get(id).is_some()
            {
                continue;
            }
            if let Some(card) = self.cards.iter().find(|c| &c.id == id).cloned() {
                self.thumb_inflight.insert(id.clone());
                let _ = self.ch.thumb.try_send(ThumbJob::Thumb {
                    id: id.clone(),
                    url: card.small_url,
                });
                dispatched += 1;
            }
        }
        self.cache.set_pinned(&visible);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;

        self.drain_events(ctx);
        self.suggestion_tick(now);
        self.accent_state.tick(dt);
        self.advance_transition(dt);
        self.advance_showcase_anim(dt);
        self.update_accent_target();
        self.dispatch_tag_counts();

        if matches!(self.view, View::Detail)
            && ctx
                .input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Backspace))
        {
            self.close_detail();
        }

        let ctrl_mod = ctx.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let shift_mod = ctx.input(|i| i.modifiers.shift);
        let key = |k: egui::Key| ctx.input(|i| i.key_pressed(k));
        let consume = |k: egui::Key| ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
        let help_toggle = (ctrl_mod && key(egui::Key::Slash))
            || (shift_mod && (key(egui::Key::Slash) || key(egui::Key::Questionmark)));
        if help_toggle {
            consume(egui::Key::Slash);
            consume(egui::Key::Questionmark);
            self.help_open = !self.help_open;
        } else if self.help_open {
            if key(egui::Key::Q) || key(egui::Key::Escape) {
                consume(egui::Key::Q);
                consume(egui::Key::Escape);
                self.help_open = false;
            }
        } else {
            match self.view {
                View::Detail => {
                    if (ctrl_mod || shift_mod) && key(egui::Key::K) {
                        consume(egui::Key::K);
                        self.zoom_step(1.15);
                    } else if (ctrl_mod || shift_mod) && key(egui::Key::J) {
                        consume(egui::Key::J);
                        self.zoom_step(1.0 / 1.15);
                    } else if key(egui::Key::Plus) {
                        consume(egui::Key::Plus);
                        self.zoom_step(1.15);
                    } else if key(egui::Key::Minus) {
                        consume(egui::Key::Minus);
                        self.zoom_step(1.0 / 1.15);
                    } else if key(egui::Key::Num0) {
                        consume(egui::Key::Num0);
                        self.reset_zoom();
                    } else if key(egui::Key::H) || key(egui::Key::ArrowLeft) {
                        consume(egui::Key::H);
                        consume(egui::Key::ArrowLeft);
                        self.pan_by(egui::vec2(40.0, 0.0));
                    } else if key(egui::Key::L) || key(egui::Key::ArrowRight) {
                        consume(egui::Key::L);
                        consume(egui::Key::ArrowRight);
                        self.pan_by(egui::vec2(-40.0, 0.0));
                    } else if key(egui::Key::K) {
                        consume(egui::Key::K);
                        self.pan_by(egui::vec2(0.0, 40.0));
                    } else if key(egui::Key::J) {
                        consume(egui::Key::J);
                        self.pan_by(egui::vec2(0.0, -40.0));
                    } else if key(egui::Key::D) {
                        consume(egui::Key::D);
                        self.start_download();
                    } else if key(egui::Key::R) {
                        consume(egui::Key::R);
                        self.refresh_wallpaper();
                    } else if key(egui::Key::C) {
                        consume(egui::Key::C);
                        if let Some(url) = self.detail.as_ref().map(|d| d.card.page_url()) {
                            self.copy(&url);
                        }
                    } else if key(egui::Key::Q) {
                        consume(egui::Key::Q);
                        self.close_detail();
                    }
                }
                View::Grid => {
                    if self.settings_open || self.search_focused || self.res_popover_open {
                        // typed input and popovers keep their own keys
                    } else if key(egui::Key::Q) {
                        consume(egui::Key::Q);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else if key(egui::Key::H) {
                        consume(egui::Key::H);
                        self.move_grid_sel(-1, 0);
                    } else if key(egui::Key::L) {
                        consume(egui::Key::L);
                        self.move_grid_sel(1, 0);
                    } else if key(egui::Key::K) {
                        consume(egui::Key::K);
                        self.move_grid_sel(0, -1);
                    } else if key(egui::Key::J) {
                        consume(egui::Key::J);
                        self.move_grid_sel(0, 1);
                    } else if key(egui::Key::G) {
                        consume(egui::Key::G);
                        if !self.cards.is_empty() {
                            let last = self.cards.len() - 1;
                            self.grid_sel = Some(if shift_mod { last } else { 0 });
                            self.grid_scroll = if shift_mod { f32::MAX } else { 0.0 };
                        }
                    } else if key(egui::Key::C) {
                        consume(egui::Key::C);
                        let url = self
                            .grid_sel
                            .and_then(|i| self.cards.get(i))
                            .map(|c| c.page_url());
                        if let Some(url) = url {
                            self.copy(&url);
                        }
                    } else if key(egui::Key::S) {
                        consume(egui::Key::S);
                        self.open_showcase();
                    } else if key(egui::Key::R) {
                        consume(egui::Key::R);
                        self.random_mode = !self.random_mode;
                        self.start_new_search();
                    } else if key(egui::Key::Slash) {
                        consume(egui::Key::Slash);
                        self.focus_search_requested = true;
                    } else if key(egui::Key::Space) {
                        consume(egui::Key::Space);
                        let selected = self.grid_sel;
                        if let Some(card) = selected.and_then(|i| self.cards.get(i)).cloned() {
                            self.open_detail(card);
                        }
                    } else if key(egui::Key::Enter) {
                        consume(egui::Key::Enter);
                        dbg!(
                            "grid enter consumed: search_focused={} settings={}",
                            self.search_focused,
                            self.settings_open
                        );
                        self.focus_search_requested = true;
                    }
                }
                View::Showcase => {
                    let menu_open = self
                        .showcase
                        .as_ref()
                        .map(|s| s.ctx_menu.is_some())
                        .unwrap_or(false);
                    if key(egui::Key::Q) || key(egui::Key::Escape) {
                        consume(egui::Key::Q);
                        consume(egui::Key::Escape);
                        if menu_open {
                            if let Some(s) = self.showcase.as_mut() {
                                s.ctx_menu = None;
                                s.ctx_confirm = None;
                            }
                        } else {
                            self.close_showcase();
                        }
                    } else if key(egui::Key::Tab) {
                        consume(egui::Key::Tab);
                        self.toggle_showcase_layout();
                    } else if key(egui::Key::R) {
                        consume(egui::Key::R);
                        self.rescan_showcase();
                    } else if menu_open {
                        // movement keys ignored while the context menu is open
                    } else {
                        let layout = self
                            .showcase
                            .as_ref()
                            .map(|s| s.layout)
                            .unwrap_or(ShowcaseLayout::Filmstrip);
                        match layout {
                            ShowcaseLayout::Filmstrip => {
                                if key(egui::Key::H) || key(egui::Key::K) {
                                    consume(egui::Key::H);
                                    consume(egui::Key::K);
                                    self.showcase_pan_left();
                                } else if key(egui::Key::L) || key(egui::Key::J) {
                                    consume(egui::Key::L);
                                    consume(egui::Key::J);
                                    self.showcase_pan_right();
                                } else if key(egui::Key::G) {
                                    consume(egui::Key::G);
                                    self.showcase_jump(shift_mod);
                                }
                            }
                            ShowcaseLayout::Grid => {
                                if key(egui::Key::H) {
                                    consume(egui::Key::H);
                                    self.showcase_move_grid(-1, 0);
                                } else if key(egui::Key::L) {
                                    consume(egui::Key::L);
                                    self.showcase_move_grid(1, 0);
                                } else if key(egui::Key::K) {
                                    consume(egui::Key::K);
                                    self.showcase_move_grid(0, -1);
                                } else if key(egui::Key::J) {
                                    consume(egui::Key::J);
                                    self.showcase_move_grid(0, 1);
                                } else if key(egui::Key::G) {
                                    consume(egui::Key::G);
                                    self.showcase_jump(shift_mod);
                                }
                            }
                        }
                    }
                }
            }
        }

        match self.view {
            View::Grid => {
                ui::top_bar::draw(self, ctx);
                ui::grid::draw(self, ctx);
                ui::settings::draw(self, ctx);
            }
            View::Detail => {
                ui::detail::draw(self, ctx);
                ui::transition::draw(ctx, self.transition.as_ref(), self.accent());
            }
            View::Showcase => {
                ui::showcase::draw(self, ctx);
            }
        }

        if self.help_open {
            ui::help::draw(ctx, self.accent(), &mut self.help_open);
        }

        self.sync_thumbnails();
        self.sync_showcase();

        if self.want_next_page {
            self.want_next_page = false;
            self.request_next_page();
        }

        self.toasts
            .retain(|(_, t)| t.elapsed() < Duration::from_secs(3));
        let fast_repaint =
            self.accent_state.animating() || self.transition.is_some() || self.showcase_animating();
        let slow_repaint = !self.toasts.is_empty()
            || self
                .tasks
                .iter()
                .any(|t| matches!(t.state, DownloadState::Active { .. }));
        if fast_repaint {
            ctx.request_repaint_after(Duration::from_millis(8));
        } else if slow_repaint {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.request_status().2 > 0 {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.suggestion_due.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        let toasts: Vec<(String, Instant)> =
            self.toasts.iter().map(|(m, t)| (m.clone(), *t)).collect();
        ui::toasts(ctx, &toasts);
    }
}

fn rgba_to_color_image(size: [usize; 2], rgba: Vec<u8>) -> egui::ColorImage {
    let pixels: Vec<Color32> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
        .collect();
    egui::ColorImage::new(size, pixels)
}

fn html_priority(job: &HtmlJob) -> u8 {
    match job {
        HtmlJob::Detail { .. } => 3,
        HtmlJob::Search { .. } => 2,
        HtmlJob::TagLookup { .. } => 1,
        HtmlJob::TagCount { .. } => 1,
    }
}

fn load_logo_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
        egui::TextureOptions::LINEAR,
    ))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "monocraft".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Monocraft.ttf")).into(),
    );
    fonts.font_data.insert(
        "monocraft_bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Monocraft-Bold.ttf")).into(),
    );
    fonts
        .families
        .get_mut(&egui::FontFamily::Proportional)
        .unwrap()
        .insert(0, "monocraft".to_owned());
    fonts
        .families
        .get_mut(&egui::FontFamily::Monospace)
        .unwrap()
        .insert(0, "monocraft".to_owned());
    fonts.families.insert(
        egui::FontFamily::Name("monocraft_bold".into()),
        vec!["monocraft_bold".to_owned()],
    );
    ctx.set_fonts(fonts);
}
