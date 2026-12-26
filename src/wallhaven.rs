use scraper::{Html, Selector};
use serde::Deserialize;

#[derive(Debug, Clone)]
pub enum FetchError {
    Network(String),
    Status(u16),
    Challenge,
    Parse(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Network(e) => write!(f, "network error: {e}"),
            FetchError::Status(code) => write!(f, "site returned HTTP {code}"),
            FetchError::Challenge => {
                write!(f, "the site blocked the request (Cloudflare challenge)")
            }
            FetchError::Parse(e) => write!(f, "page structure changed: {e}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterKind {
    Tag,
    Wildcard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub kind: FilterKind,
    pub value: String,
    pub exclude: bool,
}

impl Filter {
    pub fn same_name(&self, other: &Filter) -> bool {
        self.kind == other.kind
            && self.value.trim().to_lowercase() == other.value.trim().to_lowercase()
    }

    pub fn label(&self) -> String {
        self.value.clone()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolutionFilter {
    pub width: u32,
    pub height: u32,
    pub exact: bool,
}

impl ResolutionFilter {
    pub fn label(&self) -> String {
        format!(
            "res {} {}x{}",
            if self.exact { "=" } else { ">=" },
            self.width,
            self.height
        )
    }
}

#[derive(Debug, Clone)]
pub struct Card {
    pub id: String,
    pub small_url: String,
    pub width: u32,
    pub height: u32,
    pub png: bool,
    pub category: String,
}

impl Card {
    pub fn page_url(&self) -> String {
        format!("https://wallhaven.cc/w/{}", self.id)
    }
}

#[derive(Debug, Clone)]
pub struct SearchPage {
    pub cards: Vec<Card>,
    pub total: u64,
    pub has_next: bool,
}

#[derive(Debug, Clone)]
pub struct TagSuggestion {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub category: String,
}

#[derive(Debug, Clone)]
pub struct WallpaperDetail {
    pub id: String,
    pub original_url: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub size_text: String,
    pub category: String,
    pub purity: String,
    pub uploaded: Option<String>,
    pub uploader: String,
    pub views: String,
    pub favorites: String,
    pub source_url: Option<String>,
    pub tags: Vec<Tag>,
}

pub fn quote_tag(name: &str) -> String {
    let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

pub fn build_q(filters: &[Filter]) -> String {
    let tokens: Vec<String> = filters
        .iter()
        .map(|f| {
            let sign = if f.exclude { "-" } else { "" };
            match f.kind {
                FilterKind::Tag => format!("{sign}{}", quote_tag(&f.value)),
                FilterKind::Wildcard => format!("{sign}{}", f.value.trim()),
            }
        })
        .collect();
    tokens.join(" ")
}

pub fn search_url(
    q: &str,
    resolution: Option<ResolutionFilter>,
    page: u32,
    random: bool,
) -> String {
    let sorting = if random {
        "random"
    } else if q.trim().is_empty() {
        "date_added"
    } else {
        "relevance"
    };
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    ser.append_pair("q", q);
    ser.append_pair("categories", "111");
    ser.append_pair("purity", "100");
    ser.append_pair("sorting", sorting);
    ser.append_pair("order", "desc");
    ser.append_pair("page", &page.to_string());
    if let Some(r) = resolution {
        let value = format!("{}x{}", r.width, r.height);
        if r.exact {
            ser.append_pair("resolutions", &value);
        } else {
            ser.append_pair("atleast", &value);
        }
    }
    format!("https://wallhaven.cc/search?{}", ser.finish())
}

pub fn search_api_url(
    q: &str,
    resolution: Option<ResolutionFilter>,
    page: u32,
    random: bool,
) -> String {
    let sorting = if random {
        "random"
    } else if q.trim().is_empty() {
        "date_added"
    } else {
        "relevance"
    };
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    ser.append_pair("q", q);
    ser.append_pair("categories", "111");
    ser.append_pair("purity", "100");
    ser.append_pair("sorting", sorting);
    ser.append_pair("order", "desc");
    ser.append_pair("page", &page.to_string());
    if let Some(r) = resolution {
        let value = format!("{}x{}", r.width, r.height);
        if r.exact {
            ser.append_pair("resolutions", &value);
        } else {
            ser.append_pair("atleast", &value);
        }
    }
    format!("https://wallhaven.cc/api/v1/search?{}", ser.finish())
}

pub fn detail_api_url(id: &str) -> String {
    format!("https://wallhaven.cc/api/v1/w/{id}")
}

pub fn tag_count_api_url(tag_id: &str) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    ser.append_pair("q", &format!("id:{tag_id}"));
    ser.append_pair("page", "1");
    format!("https://wallhaven.cc/api/v1/search?{}", ser.finish())
}

pub fn tag_search_url(term: &str) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    ser.append_pair("q", term);
    format!("https://wallhaven.cc/tag/search?{}", ser.finish())
}

fn decode_entities(s: &str) -> String {
    s.replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

pub fn parse_tag_count(html: &str, tag_id: &str) -> Option<u64> {
    let doc = Html::parse_document(html);
    let main_sel = Selector::parse("div.taglist-tagmain").ok()?;
    let stats_sel = Selector::parse("div.taglist-stats").ok()?;
    let wall_sel = Selector::parse("div.taglist-wallcount").ok()?;

    let mains: Vec<_> = doc.select(&main_sel).collect();
    let stats: Vec<_> = doc.select(&stats_sel).collect();
    for (main, stats) in mains.iter().zip(stats.iter()) {
        let anchor_sel = Selector::parse("a[href]").unwrap();
        let matches = main.select(&anchor_sel).any(|a| {
            let href = a.value().attr("href").unwrap_or("");
            href.rfind("/tag/")
                .map(|pos| &href[pos + 5..] == tag_id)
                .unwrap_or(false)
        });
        if !matches {
            continue;
        }
        if let Some(wall) = stats.select(&wall_sel).next() {
            let text: String = wall.text().collect();
            let digits: String = text
                .chars()
                .filter(|c| c.is_ascii_digit() || *c == ',')
                .collect();
            return digits.replace(',', "").parse::<u64>().ok();
        }
    }
    None
}

pub fn extension_from_url(url: &str) -> String {
    let path = url.rsplit('/').next().unwrap_or("");
    let stem = path.split('?').next().unwrap_or("");
    let ext = stem
        .rsplit('.')
        .next()
        .filter(|e| !e.is_empty() && stem.contains('.') && *e != stem)
        .unwrap_or("");
    let cleaned: String = ext
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(5)
        .collect::<String>()
        .to_lowercase();
    cleaned
}

pub fn is_challenge(html: &str) -> bool {
    html.contains("Just a moment")
        || html.contains("cf-chl")
        || html.contains("Checking your browser")
}

fn parse_res(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.split('x');
    let w = parts.next()?.trim().parse::<u32>().ok()?;
    let h = parts.next()?.trim().parse::<u32>().ok()?;
    if w == 0 || h == 0 {
        None
    } else {
        Some((w, h))
    }
}

fn extract_count(text: &str) -> u64 {
    let Some(idx) = text.find(" Wallpapers found") else {
        return 0;
    };
    let prefix = &text[..idx];
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.replace(',', "").parse::<u64>().unwrap_or(0)
}

fn strip_commas(s: &str) -> String {
    s.chars().filter(|c| *c != ',').collect::<String>()
}

pub fn parse_search(html: &str) -> Result<SearchPage, FetchError> {
    if is_challenge(html) {
        return Err(FetchError::Challenge);
    }
    let doc = Html::parse_document(html);
    let fig_sel = Selector::parse("figure.thumb[data-wallpaper-id]")
        .map_err(|e| FetchError::Parse(e.to_string()))?;

    let mut cards = Vec::new();
    for fig in doc.select(&fig_sel) {
        let id = fig
            .value()
            .attr("data-wallpaper-id")
            .unwrap_or("")
            .to_string();
        if id.is_empty() {
            continue;
        }
        let small_url = fig
            .select(&Selector::parse("img.lazyload").unwrap())
            .next()
            .and_then(|i| i.value().attr("data-src").or_else(|| i.value().attr("src")))
            .unwrap_or("")
            .to_string();
        if small_url.is_empty() {
            continue;
        }
        let res_text = fig
            .select(&Selector::parse("span.wall-res").unwrap())
            .next()
            .map(|s| s.text().collect::<String>())
            .unwrap_or_default();
        let (width, height) = parse_res(res_text.trim()).unwrap_or((0, 0));
        let png = fig
            .select(&Selector::parse("span.png").unwrap())
            .next()
            .is_some();
        let classes = fig.value().attr("class").unwrap_or("");
        let category = if classes.contains("thumb-anime") {
            "anime"
        } else if classes.contains("thumb-people") {
            "people"
        } else {
            "general"
        }
        .to_string();
        cards.push(Card {
            id,
            small_url,
            width,
            height,
            png,
            category,
        });
    }

    let total = doc
        .select(&Selector::parse("header.listing-header h1").unwrap())
        .next()
        .map(|h| h.text().collect::<String>())
        .map(|t| extract_count(&t))
        .unwrap_or(0);

    let has_next = doc
        .select(&Selector::parse("a.next").unwrap())
        .next()
        .is_some();

    Ok(SearchPage {
        cards,
        total,
        has_next,
    })
}

pub fn parse_detail(html: &str, fallback_id: &str) -> Result<WallpaperDetail, FetchError> {
    if is_challenge(html) {
        return Err(FetchError::Challenge);
    }
    let doc = Html::parse_document(html);

    let img = doc
        .select(&Selector::parse("img#wallpaper").unwrap())
        .next()
        .ok_or_else(|| FetchError::Parse("wallpaper image missing".into()))?;
    let original_url = img.value().attr("src").unwrap_or("").to_string();
    if original_url.is_empty() {
        return Err(FetchError::Parse("wallpaper url missing".into()));
    }
    let id = img
        .value()
        .attr("data-wallpaper-id")
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| fallback_id.to_string());

    let res_text = doc
        .select(&Selector::parse(".showcase-resolution").unwrap())
        .next()
        .map(|s| s.text().collect::<String>())
        .unwrap_or_default();
    let (width, height) = parse_res(res_text.trim()).unwrap_or((0, 0));

    let mut uploader = String::new();
    let mut uploaded = None;
    let mut category = String::new();
    let mut purity = String::new();
    let mut size_text = String::new();
    let mut views = String::new();
    let mut favorites = String::new();
    let mut source_url = None;

    let dt_sel = Selector::parse("dt").unwrap();
    let dd_sel = Selector::parse("dd").unwrap();
    for dl in doc.select(&Selector::parse("dl").unwrap()) {
        let dts: Vec<String> = dl
            .select(&dt_sel)
            .map(|d| d.text().collect::<String>().trim().to_lowercase())
            .collect();
        let dds: Vec<_> = dl.select(&dd_sel).collect();
        for (key, dd) in dts.iter().zip(dds.iter()) {
            let text = dd.text().collect::<String>();
            let text = text.trim();
            match key.as_str() {
                "uploader" => {
                    uploader = dd
                        .select(&Selector::parse("a.username").unwrap())
                        .next()
                        .map(|a| a.text().collect::<String>().trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| text.to_string());
                    uploaded = dd
                        .select(&Selector::parse("time[datetime]").unwrap())
                        .next()
                        .and_then(|t| t.value().attr("datetime"))
                        .map(|s| s.to_string());
                }
                "category" => category = text.to_string(),
                "purity" => purity = text.to_string(),
                "size" => size_text = text.to_string(),
                "views" => views = strip_commas(text),
                "favorites" => favorites = strip_commas(text),
                "source" => {
                    source_url = dd
                        .select(&Selector::parse("a[href]").unwrap())
                        .next()
                        .and_then(|a| a.value().attr("href"))
                        .filter(|h| h.starts_with("http"))
                        .map(|h| h.to_string());
                }
                _ => {}
            }
        }
    }

    let li_sel = Selector::parse("#tags li[data-tag-id]").unwrap();
    let tag_sel = Selector::parse("a.tagname").unwrap();
    let mut tags: Vec<Tag> = Vec::new();
    for li in doc.select(&li_sel) {
        let id = li.value().attr("data-tag-id").unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let Some(anchor) = li.select(&tag_sel).next() else {
            continue;
        };
        let name = anchor.text().collect::<String>().trim().to_string();
        if name.is_empty() {
            continue;
        }
        let category = anchor
            .value()
            .attr("title")
            .map(decode_entities)
            .unwrap_or_default();
        tags.push(Tag { id, name, category });
    }

    let format = if extension_from_url(&original_url) == "png" {
        "PNG".to_string()
    } else {
        "JPG".to_string()
    };

    Ok(WallpaperDetail {
        id,
        original_url,
        width,
        height,
        format,
        size_text,
        category,
        purity,
        uploaded,
        uploader,
        views,
        favorites,
        source_url,
        tags,
    })
}

pub fn parse_tag_suggestions(html: &str) -> Vec<TagSuggestion> {
    let doc = Html::parse_document(html);
    let mut out: Vec<TagSuggestion> = Vec::new();
    let Some(sel) = Selector::parse("a[href*='/tag/']").ok() else {
        return out;
    };
    for a in doc.select(&sel) {
        let Some(href) = a.value().attr("href") else {
            continue;
        };
        let Some(pos) = href.rfind("/tag/") else {
            continue;
        };
        let id = href[pos + 5..].trim_end_matches('/').to_string();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let mut name = a.text().collect::<String>().trim().to_string();
        if name.is_empty() {
            name = a.value().attr("title").unwrap_or("").trim().to_string();
        }
        if name.is_empty() || out.iter().any(|t: &TagSuggestion| t.id == id) {
            continue;
        }
        out.push(TagSuggestion { id, name });
    }
    out
}

#[derive(Deserialize)]
struct ApiThumbs {
    #[serde(rename = "large")]
    _large: String,
    #[serde(rename = "original")]
    _original: String,
    small: String,
}

#[derive(Deserialize)]
struct ApiSearchItem {
    id: String,
    dimension_x: u32,
    dimension_y: u32,
    file_type: String,
    category: String,
    #[serde(rename = "purity")]
    _purity: String,
    thumbs: ApiThumbs,
}

#[derive(Deserialize)]
struct ApiSearchMeta {
    current_page: u32,
    last_page: u32,
    total: u64,
}

#[derive(Deserialize)]
struct ApiSearchResponse {
    data: Vec<ApiSearchItem>,
    meta: ApiSearchMeta,
}

#[derive(Deserialize)]
struct ApiUploader {
    username: String,
}

#[derive(Deserialize)]
struct ApiTag {
    id: u64,
    name: String,
    category: String,
    #[serde(rename = "category_id")]
    _category_id: u32,
    #[serde(rename = "purity")]
    _purity: String,
    #[serde(rename = "created_at")]
    _created_at: String,
}

#[derive(Deserialize)]
struct ApiDetail {
    id: String,
    path: String,
    dimension_x: u32,
    dimension_y: u32,
    file_size: u64,
    file_type: String,
    category: String,
    purity: String,
    created_at: String,
    views: u64,
    favorites: u64,
    #[serde(default)]
    source: String,
    uploader: ApiUploader,
    tags: Vec<ApiTag>,
}

pub fn with_commas(n: u64) -> String {
    let s = n.to_string();
    let len = s.len();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn human_bytes(n: u64) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1} MiB", n as f64 / (1024.0 * 1024.0))
    } else if n >= 1024 {
        format!("{:.1} KiB", n as f64 / 1024.0)
    } else {
        format!("{n} B")
    }
}

pub fn parse_search_api(json: &str) -> Result<SearchPage, FetchError> {
    let response: ApiSearchResponse =
        serde_json::from_str(json).map_err(|e| FetchError::Parse(format!("api json: {e}")))?;
    let cards = response
        .data
        .into_iter()
        .map(|item| Card {
            id: item.id,
            small_url: item.thumbs.small,
            width: item.dimension_x,
            height: item.dimension_y,
            png: item.file_type.to_lowercase().contains("png"),
            category: item.category,
        })
        .collect();
    Ok(SearchPage {
        cards,
        total: response.meta.total,
        has_next: response.meta.current_page < response.meta.last_page,
    })
}

#[derive(Deserialize)]
struct ApiDetailResponse {
    data: ApiDetail,
}

pub fn parse_detail_api(json: &str, fallback_id: &str) -> Result<WallpaperDetail, FetchError> {
    let response: ApiDetailResponse =
        serde_json::from_str(json).map_err(|e| FetchError::Parse(format!("api json: {e}")))?;
    let detail = response.data;
    let format = if detail.file_type.to_lowercase().contains("png") {
        "PNG".to_string()
    } else {
        "JPG".to_string()
    };
    let tags: Vec<Tag> = detail
        .tags
        .into_iter()
        .map(|t| Tag {
            id: t.id.to_string(),
            name: t.name,
            category: t.category,
        })
        .collect();
    Ok(WallpaperDetail {
        id: if detail.id.is_empty() {
            fallback_id.to_string()
        } else {
            detail.id
        },
        original_url: detail.path,
        width: detail.dimension_x,
        height: detail.dimension_y,
        format,
        size_text: human_bytes(detail.file_size),
        category: detail.category,
        purity: detail.purity.to_uppercase(),
        uploaded: Some(detail.created_at),
        uploader: detail.uploader.username,
        views: with_commas(detail.views),
        favorites: with_commas(detail.favorites),
        source_url: if detail.source.is_empty() {
            None
        } else {
            Some(detail.source)
        },
        tags,
    })
}

pub fn parse_tag_count_api(json: &str) -> Option<u64> {
    let response: ApiSearchResponse = serde_json::from_str(json).ok()?;
    Some(response.meta.total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search_html() -> &'static str {
        r#"<!DOCTYPE html><html><head><title>Search - wallhaven.cc</title></head><body>
<header class="listing-header"><h1>1,652 Wallpapers found  for <span>test</span></h1></header>
<div id="thumbs" class="thumbs-container">
<section class="thumb-listing-page"><ul>
<li><figure class="thumb thumb-v927xp thumb-sfw thumb-general" data-wallpaper-id="v927xp">
<img class="lazyload" data-src="https://th.wallhaven.cc/small/v9/v927xp.jpg" src="">
<div class="thumb-info"><span class="wall-res">5120 x 2880</span><span class="png"><span>PNG</span></span></div></figure></li>
<li><figure class="thumb thumb-28eley thumb-sfw thumb-anime" data-wallpaper-id="28eley">
<img class="lazyload" data-src="https://th.wallhaven.cc/small/28/28eley.jpg" src="">
<div class="thumb-info"><span class="wall-res">2560 x 1440</span></div></figure></li>
</ul></section>
<ul class="pagination"><a class="next" href="https://wallhaven.cc/search?q=test&page=2">next</a></ul>
</div></body></html>"#
    }

    fn detail_html() -> &'static str {
        r#"<!DOCTYPE html><html><head><title>Wallpaper - wallhaven.cc</title></head><body>
<img id="wallpaper" src="https://w.wallhaven.cc/full/v9/wallhaven-v927xp.jpg" data-wallpaper-id="v927xp">
<div class="showcase-resolution" title="16:9">5120 x 2880</div>
<dl>
<dt>Uploader</dt><dd class="showcase-uploader"><a class="username usergroup-2" href="https://wallhaven.cc/user/kavokonkav">kavokonkav</a><time title="2021-12-25 17:41:29" datetime="2021-12-25T17:41:29+00:00">4 years ago</time></dd>
<dt>Category</dt><dd>General</dd>
<dt>Purity</dt><dd><span class="purity sfw">SFW</span></dd>
<dt>Size</dt><dd>1.5 MiB</dd>
<dt>Views</dt><dd>17,937</dd>
<dt>Favorites</dt><dd><a>6</a></dd>
<dt>Source</dt><dd><a href="https://example.com/art">art site</a></dd>
</dl>
<ul id="tags">
<li class="tag tag-sfw" data-tag-id="2908"><a class="tagname" rel="tag" href="https://wallhaven.cc/tag/2908" title="Entertainment &amp;gt; Games">Cyberpunk 2077</a></li>
<li class="tag tag-sfw" data-tag-id="376"><a class="tagname" rel="tag" href="https://wallhaven.cc/tag/376" title="Miscellaneous">cyberpunk</a></li>
<li class="tag tag-sfw" data-tag-id="99999"><a class="tagname" rel="tag" href="https://wallhaven.cc/tag/99999" title="People &amp;gt; Artists">ulup</a></li>
</ul></body></html>"#
    }

    #[test]
    fn build_q_combines_kinds() {
        let filters = vec![
            Filter {
                kind: FilterKind::Tag,
                value: "old car".into(),
                exclude: false,
            },
            Filter {
                kind: FilterKind::Wildcard,
                value: "cyber*".into(),
                exclude: false,
            },
            Filter {
                kind: FilterKind::Tag,
                value: "rain".into(),
                exclude: true,
            },
        ];
        assert_eq!(build_q(&filters), "\"old car\" cyber* -\"rain\"");
    }

    #[test]
    fn build_q_escapes_quotes() {
        let filters = vec![Filter {
            kind: FilterKind::Tag,
            value: "a\"b\\c".into(),
            exclude: false,
        }];
        assert_eq!(build_q(&filters), r#""a\"b\\c""#);
    }

    #[test]
    fn search_url_encodes_parameters() {
        let url = search_url("cyberpunk city", None, 1, false);
        assert!(url.starts_with("https://wallhaven.cc/search?"));
        assert!(url.contains("sorting=relevance"));
        assert!(url.contains("page=1"));
        assert!(!url.contains("atleast"));
        assert!(!url.contains("resolutions"));

        let url = search_url("", None, 2, false);
        assert!(url.contains("sorting=date_added"));

        let url = search_url(
            "cyberpunk",
            Some(ResolutionFilter {
                width: 3840,
                height: 2160,
                exact: false,
            }),
            1,
            false,
        );
        assert!(url.contains("atleast=3840x2160"));

        let url = search_url(
            "cyberpunk",
            Some(ResolutionFilter {
                width: 1920,
                height: 1080,
                exact: true,
            }),
            1,
            false,
        );
        assert!(url.contains("resolutions=1920x1080"));

        let url = search_url("cyberpunk", None, 1, true);
        assert!(url.contains("sorting=random"));
    }

    #[test]
    fn parse_search_extracts_cards() {
        let page = parse_search(search_html()).unwrap();
        assert_eq!(page.total, 1652);
        assert!(page.has_next);
        assert_eq!(page.cards.len(), 2);
        let first = &page.cards[0];
        assert_eq!(first.id, "v927xp");
        assert_eq!(first.width, 5120);
        assert_eq!(first.height, 2880);
        assert!(first.png);
        assert_eq!(first.category, "general");
        assert_eq!(page.cards[1].category, "anime");
    }

    #[test]
    fn parse_search_zero_results() {
        let html = search_html()
            .replace("1,652 Wallpapers found", "0 Wallpapers found")
            .replace("class=\"thumb", "class=\"gone");
        let page = parse_search(&html).unwrap();
        assert_eq!(page.total, 0);
        assert!(page.cards.is_empty());
    }

    #[test]
    fn parse_search_rejects_challenge() {
        let html = "<html><head><title>Just a moment...</title></head><body>cf-chl</body></html>";
        assert!(matches!(parse_search(html), Err(FetchError::Challenge)));
    }

    #[test]
    fn parse_detail_extracts_metadata() {
        let detail = parse_detail(detail_html(), "v927xp").unwrap();
        assert_eq!(detail.id, "v927xp");
        assert_eq!(detail.width, 5120);
        assert_eq!(detail.height, 2880);
        assert_eq!(detail.uploader, "kavokonkav");
        assert_eq!(detail.views, "17937");
        assert_eq!(detail.favorites, "6");
        assert_eq!(
            detail.source_url.as_deref(),
            Some("https://example.com/art")
        );
        assert_eq!(detail.tags.len(), 3);
        assert_eq!(detail.tags[0].name, "Cyberpunk 2077");
        assert_eq!(detail.tags[0].category, "Entertainment > Games");
        assert_eq!(detail.tags[0].id, "2908");
        assert_eq!(detail.tags[2].name, "ulup");
        assert_eq!(detail.tags[2].category, "People > Artists");
        assert_eq!(detail.format, "JPG");
    }

    #[test]
    #[ignore]
    fn live_k8v7l7_pipeline() {
        let agent = ureq::AgentBuilder::new()
            .user_agent("jarwalls-tests")
            .build();

        let search_json = agent
            .get(&search_api_url("ulup", None, 1, false))
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        let page = parse_search_api(&search_json).unwrap();
        assert!(page.cards.iter().any(|c| c.id == "k8v7l7"));

        let detail_json = agent
            .get(&detail_api_url("k8v7l7"))
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        let detail = parse_detail_api(&detail_json, "k8v7l7").unwrap();
        let artist = crate::filename::artist_from_tags(&detail.tags).expect("artist detected");
        assert_eq!(artist, "ulup");

        let mut counts = std::collections::HashMap::new();
        for tag in &detail.tags {
            let body = agent
                .get(&tag_count_api_url(&tag.id))
                .call()
                .map_err(|e| e.to_string())
                .and_then(|r| r.into_string().map_err(|e| e.to_string()));
            if let Ok(body) = body {
                if let Some(count) = parse_tag_count_api(&body) {
                    counts.insert(tag.id.clone(), count);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(700));
        }
        let name = crate::filename::planned_filename(
            &detail.tags,
            &counts,
            &format!("wallhaven_{}", detail.id),
            "jpg",
        );
        assert!(name.ends_with("-by-ulup.jpg"));
        assert!(name.len() <= 200);
        println!("artist={artist}");
        println!("counts_collected={}", counts.len());
        println!("filename={name}");
    }

    #[test]
    fn parse_tag_count_filters_by_id() {
        let html = r#"<div id="taglist" class="grid">
<div class="taglist-tagmain"><span class="taglist-name"><a class="sfw" href="https://wallhaven.cc/tag/185322" title="ulup">ulup</a></span></div>
<div class="taglist-stats"><div class="taglist-wallcount"><i></i>&nbsp;5 </div></div>
<div class="taglist-tagmain"><span class="taglist-name"><a class="sfw" href="https://wallhaven.cc/tag/5" title="anime girls">anime girls</a></span></div>
<div class="taglist-stats"><div class="taglist-wallcount"><i></i>&nbsp;1,234 </div></div>
</div>"#;
        assert_eq!(parse_tag_count(html, "185322"), Some(5));
        assert_eq!(parse_tag_count(html, "5"), Some(1234));
        assert_eq!(parse_tag_count(html, "404"), None);
    }

    #[test]
    fn parse_tag_suggestions_dedups() {
        let html = r#"<a href="https://wallhaven.cc/tag/35811" title="cyber">cyber</a>
<a href="https://wallhaven.cc/tag/69020">cyber city</a>
<a href="https://wallhaven.cc/tag/35811">cyber again</a>"#;
        let tags = parse_tag_suggestions(html);
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].id, "35811");
        assert_eq!(tags[1].name, "cyber city");
    }

    #[test]
    fn extension_from_url_variants() {
        assert_eq!(
            extension_from_url("https://w.wallhaven.cc/full/v9/wallhaven-v927xp.jpg"),
            "jpg"
        );
        assert_eq!(
            extension_from_url("https://w.wallhaven.cc/full/v9/wallhaven-v927xp.PNG?x=1"),
            "png"
        );
        assert_eq!(
            extension_from_url("https://w.wallhaven.cc/full/v9/wallhaven-v927xp"),
            ""
        );
    }

    fn api_search_fixture() -> &'static str {
        r##"{"data":[
{"id":"x655xl","url":"https://wallhaven.cc/w/x655xl","short_url":"https://whvn.cc/x655xl","views":31914,"favorites":207,"source":"","purity":"sfw","category":"anime","dimension_x":7680,"dimension_y":4320,"resolution":"7680x4320","ratio":"1.78","file_size":3272413,"file_type":"image/jpeg","created_at":"2022-09-19 11:58:39","colors":["#000000"],"path":"https://w.wallhaven.cc/full/x6/wallhaven-x655xl.jpg","thumbs":{"large":"https://th.wallhaven.cc/lg/x6/x655xl.jpg","original":"https://th.wallhaven.cc/orig/x6/x655xl.jpg","small":"https://th.wallhaven.cc/small/x6/x655xl.jpg"}},
{"id":"e7wrvv","url":"https://wallhaven.cc/w/e7wrvv","views":1,"favorites":0,"source":"","purity":"sfw","category":"general","dimension_x":1920,"dimension_y":1080,"resolution":"1920x1080","ratio":"1.78","file_size":100,"file_type":"image/png","created_at":"2023-01-01 00:00:00","colors":["#000000"],"path":"https://w.wallhaven.cc/full/e7/wallhaven-e7wrvv.png","thumbs":{"large":"https://th.wallhaven.cc/lg/e7/e7wrvv.jpg","original":"https://th.wallhaven.cc/orig/e7/e7wrvv.jpg","small":"https://th.wallhaven.cc/small/e7/e7wrvv.jpg"}}],
"meta":{"current_page":1,"last_page":258,"per_page":24,"total":6189,"query":"cyberpunk","seed":null}}"##
    }

    #[test]
    fn parse_search_api_extracts_cards() {
        let page = parse_search_api(api_search_fixture()).unwrap();
        assert_eq!(page.total, 6189);
        assert!(page.has_next);
        assert_eq!(page.cards.len(), 2);
        assert_eq!(page.cards[0].id, "x655xl");
        assert_eq!(page.cards[0].width, 7680);
        assert_eq!(page.cards[0].height, 4320);
        assert!(!page.cards[0].png);
        assert_eq!(page.cards[0].category, "anime");
        assert_eq!(
            page.cards[0].small_url,
            "https://th.wallhaven.cc/small/x6/x655xl.jpg"
        );
        assert!(page.cards[1].png);
    }

    fn api_detail_fixture() -> &'static str {
        r##"{"data":{"id":"k8v7l7","url":"https://wallhaven.cc/w/k8v7l7","short_url":"https://whvn.cc/k8v7l7","dimension_x":3072,"dimension_y":4096,"ratio":"0.75","file_size":589464,"file_type":"image/jpeg","created_at":"2026-12-24 10:18:05","colors":["#000000"],"path":"https://w.wallhaven.cc/full/k8/wallhaven-k8v7l7.jpg","category":"anime","purity":"sfw","views":12345,"favorites":18,"source":"https://x.com/ULUP_MH/status/1","uploader":{"username":"Bishoujo","group":"User"},"tags":[{"id":5,"name":"anime girls","alias":"","category_id":20,"category":"Characters","purity":"sfw","created_at":"2014-02-02 12:13:12"},{"id":185322,"name":"ulup","alias":"","category_id":47,"category":"Artists","purity":"sfw","created_at":"2026-12-24 10:13:21"}]}}"##
    }

    #[test]
    fn parse_detail_api_extracts_metadata() {
        let detail = parse_detail_api(api_detail_fixture(), "k8v7l7").unwrap();
        assert_eq!(detail.id, "k8v7l7");
        assert_eq!(detail.width, 3072);
        assert_eq!(detail.height, 4096);
        assert_eq!(detail.format, "JPG");
        assert_eq!(detail.size_text, "575.6 KiB");
        assert_eq!(detail.uploader, "Bishoujo");
        assert_eq!(detail.views, "12,345");
        assert_eq!(detail.favorites, "18");
        assert_eq!(
            detail.source_url.as_deref(),
            Some("https://x.com/ULUP_MH/status/1")
        );
        assert_eq!(detail.tags.len(), 2);
        assert_eq!(detail.tags[1].name, "ulup");
        assert_eq!(detail.tags[1].category, "Artists");
        assert_eq!(
            crate::filename::artist_from_tags(&detail.tags).as_deref(),
            Some("ulup")
        );
    }

    #[test]
    fn parse_tag_count_api_reads_total() {
        assert_eq!(parse_tag_count_api(api_search_fixture()), Some(6189));
        assert_eq!(parse_tag_count_api("{ nope"), None);
    }
}
