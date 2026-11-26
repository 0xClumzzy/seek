//! Seek — a native desktop app for finding Botswana tech attachments and internships.
//!
//! Browse 184 Botswana tech companies, filter by category and opportunity type,
//! and use Research mode to keep the dataset honest and current. Data:
//! bundled companies.json (compiled in; verified entries flagged honestly).

#![forbid(unsafe_code)]

mod data;

use data::{Company, Db};
use rune::tok::{self, type_};
use rune::{
    AppSpec, Color, Cx, El, ScrollSpec, TextEdit, TextStyle, col, el, oklch, row, text,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Command;

const PAGE_SIZE: usize = 14;
const ALL: &str = "all";
const AUDIT_FILE: &str = "research-log.json";
const CATEGORIES: [&str; 8] = [
    "all",
    "gov-parastatal",
    "bank",
    "insurance",
    "fintech",
    "it-services",
    "startup",
    "bd ih-member",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Browse,
    Dashboard,
    Research,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LinkCheck {
    name: String,
    url: String,
    kind: String,
    status: String,
    code: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Audit {
    checked_at: String,
    total: usize,
    ok: usize,
    blocked: usize,
    unreachable: usize,
    error: usize,
    results: Vec<LinkCheck>,
}

struct Health {
    duplicate_slugs: Vec<String>,
    missing_website: usize,
    missing_careers: usize,
    unknown_attachment: usize,
    unknown_internship: usize,
    bad_urls: usize,
    stale_days: Option<i64>,
}

pub struct State {
    db: Db,
    query: TextEdit,
    category: &'static str,
    attachment_only: bool,
    internship_only: bool,
    verified_only: bool,
    page: usize,
    selected: Option<String>,
    mode: Mode,
    data_path: Option<String>,
    notice: Option<String>,
    audit: Audit,
    audit_filter: &'static str,
}

impl Default for State {
    fn default() -> Self {
        Self {
            db: data::load(),
            query: TextEdit::new(""),
            category: ALL,
            attachment_only: false,
            internship_only: false,
            verified_only: false,
            page: 0,
            selected: None,
            mode: Mode::Browse,
            data_path: None,
            notice: None,
            audit: load_audit(),
            audit_filter: "all",
        }
    }
}

impl State {
    fn filtered(&self) -> Vec<&Company> {
        let q = self.query.text.trim().to_lowercase();
        let mut out: Vec<&Company> = self
            .db
            .companies
            .iter()
            .filter(|c| self.category == ALL || c.category == self.category)
            .filter(|c| !self.attachment_only || c.offers_attachment == Some(true))
            .filter(|c| !self.internship_only || c.offers_internship == Some(true))
            .filter(|c| !self.verified_only || c.verified)
            .filter(|c| c.matches(&q))
            .collect();
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    fn selected_company(&self) -> Option<&Company> {
        self.selected
            .as_ref()
            .and_then(|slug| self.db.companies.iter().find(|c| &c.slug == slug))
    }
}

// ---------- small UI helpers ----------

fn chip(label: &str, active: bool, key: &str) -> El {
    let t = tok::theme(true);
    el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .size(label.len() as f32 * 7.0 + 18.0, 26.0)
        .radius(13.0)
        .fill(if active { tok::accent(0, true) } else { t.control_off })
        .child(text(label).font(type_::LABEL).color(if active { Color::WHITE } else { t.text }))
}

fn nav_item(label: &str, active: bool, key: &str) -> El {
    let t = tok::theme(true);
    el()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .w_full()
        .h(34.0)
        .padding(8.0)
        .radius(8.0)
        .fill(if active { tok::accent(0, true) } else { Color::TRANSPARENT })
        .child(text(label).font(type_::BODY).color(if active { Color::WHITE } else { t.text }))
}

fn section(label: &str) -> El {
    let t = tok::theme(true);
    text(label)
        .font(TextStyle::new(15.0, 600.0))
        .color(t.text)
}

fn field(label: &str, value: String) -> El {
    let t = tok::theme(true);
    col()
        .gap(2.0)
        .child(text(label).font(type_::LABEL).color(t.text_secondary))
        .child(text(value).font(type_::BODY).color(t.text))
}

fn stat_card(label: &str, value: String) -> El {
    let t = tok::theme(true);
    col()
        .gap(2.0)
        .padding(14.0)
        .radius(12.0)
        .fill(t.card)
        .grow(1.0)
        .child(text(value).font(TextStyle::new(24.0, 650.0)).color(t.text))
        .child(text(label).font(type_::LABEL).color(t.text_secondary))
}

fn health_row(label: &str, value: String) -> El {
    let t = tok::theme(true);
    row()
        .w_full()
        .gap(8.0)
        .child(
            text(label.to_string())
                .font(type_::BODY)
                .color(t.text)
                .grow(1.0),
        )
        .child(text(value).font(type_::BODY).color(t.text_secondary))
}

fn divider() -> El {
    let t = tok::theme(true);
    el().w_full().h(1.0).fill(t.separator)
}

fn cat_count(db: &Db, cat: &str) -> usize {
    db.companies.iter().filter(|c| c.category == cat).count()
}

fn top_locations(db: &Db) -> Vec<(String, usize)> {
    let mut m: HashMap<String, usize> = HashMap::new();
    for c in &db.companies {
        for l in &c.location {
            *m.entry(l.clone()).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(6);
    v
}

fn jstr(v: &serde_json::Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(|s| s.to_string())
}

fn check_status(code: &str) -> &'static str {
    if code.starts_with('2') || code.starts_with('3') {
        "ok"
    } else if code == "403" || code == "429" {
        "blocked"
    } else if code == "000" {
        "unreachable"
    } else {
        "error"
    }
}

fn status_color(status: &str) -> Color {
    match status {
        "ok" => oklch(0.72, 0.16, 155.0),
        "blocked" => oklch(0.78, 0.14, 80.0),
        "unreachable" => oklch(0.68, 0.18, 28.0),
        _ => oklch(0.72, 0.10, 280.0),
    }
}

fn status_pill(status: &str, code: &str) -> El {
    let c = status_color(status);
    el()
        .padding(4.0)
        .px(8.0)
        .radius(999.0)
        .fill(c.alpha(0.18))
        .child(
            text(format!("{status} {code}"))
                .font(type_::LABEL)
                .color(c),
        )
}

fn tally(results: &[LinkCheck]) -> (usize, usize, usize, usize) {
    let mut ok = 0;
    let mut blocked = 0;
    let mut unreachable = 0;
    let mut error = 0;
    for r in results {
        match r.status.as_str() {
            "ok" => ok += 1,
            "blocked" => blocked += 1,
            "unreachable" => unreachable += 1,
            _ => error += 1,
        }
    }
    (ok, blocked, unreachable, error)
}

fn check_one(name: String, url: String, kind: String) -> LinkCheck {
    let out = Command::new("curl")
        .args([
            "-sS",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "-m",
            "4",
            "-L",
            "-A",
            "seek/0.1",
        ])
        .arg(&url)
        .output();
    let code = out
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "000".into());
    let status = check_status(&code).to_string();
    LinkCheck {
        name,
        url,
        kind,
        status,
        code,
    }
}

/// Audit every distinct company website, careers page, and portal URL.
/// Runs 12 curl workers so a full audit stays around a minute on a slow link.
fn run_audit(db: &Db) -> Audit {
    let mut seen: HashMap<String, bool> = HashMap::new();
    let mut targets: Vec<(String, String, String)> = Vec::new();
    for c in &db.companies {
        for (kind, url) in [("site", &c.website), ("careers", &c.careers_url)] {
            if let Some(u) = url {
                if u.starts_with("http") && seen.insert(u.clone(), true).is_none() {
                    targets.push((c.name.clone(), u.clone(), kind.to_string()));
                }
            }
        }
    }
    for p in &db.portals {
        if let Some(u) = &p.url {
            if u.starts_with("http") && seen.insert(u.clone(), true).is_none() {
                targets.push((p.name.clone(), u.clone(), "portal".into()));
            }
        }
    }

    let workers = 12;
    let chunk_size = targets.len().div_ceil(workers);
    let chunks: Vec<Vec<(String, String, String)>> = if chunk_size == 0 {
        Vec::new()
    } else {
        targets.chunks(chunk_size).map(|c| c.to_vec()).collect()
    };
    let mut results: Vec<LinkCheck> = std::thread::scope(|scope| {
        let handles: Vec<_> = chunks
            .into_iter()
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .into_iter()
                        .map(|(n, u, k)| check_one(n, u, k))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    results.sort_by(|a, b| a.status.cmp(&b.status).then(a.name.cmp(&b.name)));
    let (ok, blocked, unreachable, error) = tally(&results);
    Audit {
        checked_at: now_iso(),
        total: results.len(),
        ok,
        blocked,
        unreachable,
        error,
        results,
    }
}

fn now_iso() -> String {
    Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

fn load_audit() -> Audit {
    std::fs::read_to_string(AUDIT_FILE)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_audit(audit: &Audit) {
    if let Ok(json) = serde_json::to_string_pretty(audit) {
        let _ = std::fs::write(AUDIT_FILE, json);
    }
}

fn open_url(url: &str) {
    let _ = Command::new("xdg-open").arg(url).spawn();
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_ymd(s: &str) -> Option<(i64, i64, i64)> {
    let mut it = s.split('-');
    let y = it.next()?.parse().ok()?;
    let m = it.next()?.parse().ok()?;
    let d = it.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

fn today_days() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0)
}

fn days_since(date: &str) -> Option<i64> {
    let (y, m, d) = parse_ymd(date)?;
    Some(today_days() - days_from_civil(y, m, d))
}

fn health(db: &Db) -> Health {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for c in &db.companies {
        *seen.entry(c.slug.as_str()).or_default() += 1;
    }
    let mut duplicate_slugs: Vec<String> = seen
        .into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|(s, _)| s.to_string())
        .collect();
    duplicate_slugs.sort();
    Health {
        duplicate_slugs,
        missing_website: db.companies.iter().filter(|c| c.website.is_none()).count(),
        missing_careers: db.companies.iter().filter(|c| c.careers_url.is_none()).count(),
        unknown_attachment: db
            .companies
            .iter()
            .filter(|c| c.offers_attachment.is_none())
            .count(),
        unknown_internship: db
            .companies
            .iter()
            .filter(|c| c.offers_internship.is_none())
            .count(),
        bad_urls: db
            .companies
            .iter()
            .flat_map(|c| [c.website.as_ref(), c.careers_url.as_ref()])
            .flatten()
            .filter(|u| !u.starts_with("http"))
            .count()
            + db
                .portals
                .iter()
                .filter_map(|p| p.url.as_ref())
                .filter(|u| !u.starts_with("http"))
                .count(),
        stale_days: days_since(&db.last_verified),
    }
}

// ---------- sidebar ----------

fn sidebar(s: &State) -> El {
    let t = tok::theme(true);
    col()
        .w(236.0)
        .h_full()
        .fill(t.card)
        .padding(16.0)
        .gap(6.0)
        .child(
            col()
                .w_full()
                .gap(14.0)
                .child(
                    row()
                        .gap(12.0)
                        .child(
                            el()
                                .size(40.0, 40.0)
                                .radius(12.0)
                                .gradient(oklch(0.72, 0.18, 250.0), oklch(0.56, 0.20, 285.0))
                                .border(1.0, Color::WHITE.alpha(0.10))
                                .child(
                                    text("0x")
                                        .font(TextStyle::new(17.0, 750.0))
                                        .color(Color::WHITE),
                                ),
                        )
                        .child(
                            col()
                                .gap(2.0)
                                .child(text("Seek").font(TextStyle::new(22.0, 720.0)).color(t.text))
                                .child(
                                    text("Botswana tech opportunities")
                                        .font(type_::LABEL)
                                        .color(t.text_secondary),
                                ),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .padding(12.0)
                        .radius(12.0)
                        .fill(oklch(0.24, 0.03, 260.0))
                        .border(1.0, Color::WHITE.alpha(0.06))
                        .child(
                            text("Find your next move")
                                .font(TextStyle::new(13.0, 600.0))
                                .color(t.text),
                        )
                        .child(
                            text("Attachments \u{00b7} internships \u{00b7} verified leads")
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        ),
                ),
        )
        .child(el().h(10.0))
        .child(
            nav_item("Browse", s.mode == Mode::Browse, "nav-browse")
                .on_press(|st: &mut State| st.mode = Mode::Browse),
        )
        .child(
            nav_item("Dashboard", s.mode == Mode::Dashboard, "nav-dashboard")
                .on_press(|st: &mut State| st.mode = Mode::Dashboard),
        )
        .child(
            nav_item("Research", s.mode == Mode::Research, "nav-research")
                .on_press(|st: &mut State| st.mode = Mode::Research),
        )
        .child(el().h(8.0))
        .child(divider())
        .child(el().h(8.0))
        .child(
            text("DATASET")
                .font(type_::SECTION)
                .color(t.text_secondary),
        )
        .child(
            row()
                .w_full()
                .child(text("Companies").font(type_::BODY).color(t.text_secondary))
                .child(el().grow(1.0))
                .child(
                    text(s.db.companies.len().to_string())
                        .font(type_::BODY)
                        .color(t.text),
                ),
        )
        .child(
            row()
                .w_full()
                .child(text("Verified").font(type_::BODY).color(t.text_secondary))
                .child(el().grow(1.0))
                .child(
                    text(
                        s.db.companies
                            .iter()
                            .filter(|c| c.verified)
                            .count()
                            .to_string(),
                    )
                    .font(type_::BODY)
                    .color(t.text),
                ),
        )
        .child(
            row()
                .w_full()
                .child(text("Attachment").font(type_::BODY).color(t.text_secondary))
                .child(el().grow(1.0))
                .child(
                    text(
                        s.db.companies
                            .iter()
                            .filter(|c| c.offers_attachment == Some(true))
                            .count()
                            .to_string(),
                    )
                    .font(type_::BODY)
                    .color(t.text),
                ),
        )
        .child(
            row()
                .w_full()
                .child(text("Internship").font(type_::BODY).color(t.text_secondary))
                .child(el().grow(1.0))
                .child(
                    text(
                        s.db.companies
                            .iter()
                            .filter(|c| c.offers_internship == Some(true))
                            .count()
                            .to_string(),
                    )
                    .font(type_::BODY)
                    .color(t.text),
                ),
        )
        .child(el().grow(1.0))
        .child(divider())
        .child(
            text(format!("Last verified {}", s.db.last_verified))
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
}

// ---------- header ----------

fn header(s: &State) -> El {
    let t = tok::theme(true);
    let (title, subtitle) = match s.mode {
        Mode::Browse => (
            "Browse companies",
            "Search, filter and open a company to see how to apply.",
        ),
        Mode::Dashboard => (
            "Dashboard",
            "Coverage at a glance, with honest known-vs-unknown counts.",
        ),
        Mode::Research => (
            "Research",
            "Keep the dataset current: reload, re-check links, review sources.",
        ),
    };
    row()
        .w_full()
        .padding(20.0)
        .gap(16.0)
        .child(
            col()
                .grow(1.0)
                .gap(4.0)
                .child(text(title).font(TextStyle::new(22.0, 650.0)).color(t.text))
                .child(text(subtitle).font(type_::LABEL).color(t.text_secondary)),
        )
        .child(
            rune::text_input(&s.query, TextStyle::new(14.0, 400.0))
                .key("search")
                .role("searchbox")
                .label("Search companies")
                .size(340.0, 36.0)
                .on_edit(|st: &mut State| {
                    st.page = 0;
                    st.mode = Mode::Browse;
                    &mut st.query
                }),
        )
}

// ---------- browse ----------

fn filter_bar(s: &State) -> El {
    col()
        .w_full()
        .padding(8.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .children(CATEGORIES.iter().map(|cat| {
                    let key = format!("cat-{cat}");
                    chip(cat, s.category == *cat, &key).on_press(move |st: &mut State| {
                        st.category = match *cat {
                            "all" => ALL,
                            "gov-parastatal" => "gov-parastatal",
                            "bank" => "bank",
                            "insurance" => "insurance",
                            "fintech" => "fintech",
                            "it-services" => "it-services",
                            "startup" => "startup",
                            _ => "bd ih-member",
                        };
                        st.page = 0;
                    })
                })),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    chip("attachment", s.attachment_only, "f-attachment").on_press(
                        |st: &mut State| {
                            st.attachment_only = !st.attachment_only;
                            st.page = 0;
                        },
                    ),
                )
                .child(
                    chip("internship", s.internship_only, "f-internship").on_press(
                        |st: &mut State| {
                            st.internship_only = !st.internship_only;
                            st.page = 0;
                        },
                    ),
                )
                .child(
                    chip("verified", s.verified_only, "f-verified").on_press(|st: &mut State| {
                        st.verified_only = !st.verified_only;
                        st.page = 0;
                    }),
                ),
        )
}

fn browse_view(s: &State) -> El {
    let t = tok::theme(true);
    let filtered = s.filtered();
    let total_pages = filtered.len().div_ceil(PAGE_SIZE).max(1);
    let page = s.page.min(total_pages - 1);
    let page_items: Vec<&Company> = filtered
        .iter()
        .skip(page * PAGE_SIZE)
        .take(PAGE_SIZE)
        .copied()
        .collect();

    let mut list = col().gap(4.0).padding(8.0);
    for c in page_items {
        let slug = c.slug.clone();
        let active = s.selected.as_deref() == Some(c.slug.as_str());
        let att = c.offers_attachment == Some(true);
        let inn = c.offers_internship == Some(true);
        let badge = match (att, inn) {
            (true, true) => "ATTACH + INTERN",
            (true, false) => "ATTACH",
            (false, true) => "INTERN",
            _ => "",
        };
        let marks = format!(
            "{}{} {}",
            if c.verified { "\u{2713}" } else { "\u{00b7}" },
            if c.citizens_only == Some(true) {
                " citizens-only"
            } else {
                ""
            },
            badge
        );
        let card = col()
            .key(format!("company-{}", c.slug))
            .role("button")
            .label(c.name.clone())
            .focusable(true)
            .gap(3.0)
            .padding(12.0)
            .radius(10.0)
            .fill(if active { t.control_off } else { t.card })
            .on_press(move |st: &mut State| st.selected = Some(slug.clone()))
            .child(text(c.name.clone()).font(type_::BODY).color(t.text))
            .child(
                text(format!("{} \u{00b7} {}", c.category, c.location_label()))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            )
            .child(text(marks).font(type_::LABEL).color(tok::accent(0, true)));
        list = list.child(card);
    }

    let pager = row()
        .gap(8.0)
        .padding(8.0)
        .child(
            chip("prev", false, "prev")
                .on_press(|st: &mut State| st.page = st.page.saturating_sub(1)),
        )
        .child(
            chip("next", false, "next").on_press(move |st: &mut State| {
                st.page = (st.page + 1).min(total_pages - 1);
            }),
        );

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(filter_bar(s))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(0.0)
                .child(
                    col()
                        .w(430.0)
                        .h_full()
                        .min_h(0.0)
                        .child(
                            text(format!(
                                "{} matching \u{00b7} page {}/{}",
                                filtered.len(),
                                page + 1,
                                total_pages
                            ))
                            .font(type_::LABEL)
                            .color(t.text_secondary)
                            .padding(8.0),
                        )
                        .child(
                            col()
                                .key("list-scroll")
                                .grow(1.0)
                                .min_h(0.0)
                                .scroll(ScrollSpec { stick_bottom: false })
                                .child(list),
                        )
                        .child(pager),
                )
                .child(detail_panel(s).grow(1.0).min_w(0.0).min_h(0.0)),
        )
}

fn detail_panel(s: &State) -> El {
    let t = tok::theme(true);
    let mut panel = col().gap(10.0).padding(18.0);

    let Some(c) = s.selected_company() else {
        let unknown_attach = s
            .db
            .companies
            .iter()
            .filter(|c| c.offers_attachment.is_none())
            .count();
        panel = panel
            .child(section("Overview"))
            .child(
                text(format!(
                    "{} companies, {} verified. Pick a company on the left for links, notes and application details.",
                    s.db.companies.len(),
                    s.db.companies.iter().filter(|c| c.verified).count()
                ))
                .font(type_::BODY)
                .color(t.text_secondary),
            )
            .child(
                row()
                    .gap(8.0)
                    .child(stat_card(
                        "companies",
                        s.db.companies.len().to_string(),
                    ))
                    .child(stat_card(
                        "verified",
                        s.db.companies.iter().filter(|c| c.verified).count().to_string(),
                    ))
                    .child(stat_card(
                        "attachment",
                        s.db.companies
                            .iter()
                            .filter(|c| c.offers_attachment == Some(true))
                            .count()
                            .to_string(),
                    ))
                    .child(stat_card(
                        "internship",
                        s.db.companies
                            .iter()
                            .filter(|c| c.offers_internship == Some(true))
                            .count()
                            .to_string(),
                    )),
            )
            .child(
                text(format!(
                    "{} companies have no attachment status recorded \u{2014} unknown is not the same as \u{201c}no\u{201d}.",
                    unknown_attach
                ))
                .font(type_::LABEL)
                .color(t.text_secondary),
            )
            .child(divider())
            .child(section("Before you apply"))
            .child(
                text("CV + cover letter + placement letter from your institution + certified transcripts + certified Omang. Many employers do not accept hand delivery.")
                    .font(type_::BODY)
                    .color(t.text),
            )
            .child(
                text(format!("{} job portals are listed under Research.", s.db.portals.len()))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        return col()
            .h_full()
            .min_h(0.0)
            .fill(t.bg)
            .child(
                col()
                    .key("detail-scroll")
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(panel),
            );
    };

    panel = panel
        .child(text(c.name.clone()).font(TextStyle::new(20.0, 650.0)).color(t.text))
        .child(
            text(format!(
                "{}{} \u{00b7} {}",
                c.category,
                c.ownership
                    .as_deref()
                    .map(|o| format!(" \u{00b7} {o}"))
                    .unwrap_or_default(),
                c.location_label()
            ))
            .font(type_::LABEL)
            .color(t.text_secondary),
        );

    let mut flags = String::new();
    if c.verified {
        flags.push_str("\u{2713} verified from sources");
    } else {
        flags.push_str("\u{00b7} unverified \u{2014} check manually");
    }
    if c.offers_attachment == Some(true) {
        flags.push_str(" \u{00b7} attachment");
    }
    if c.offers_internship == Some(true) {
        flags.push_str(" \u{00b7} internship");
    }
    if c.citizens_only == Some(true) {
        flags.push_str(" \u{00b7} Botswana citizens only");
    }
    panel = panel.child(text(flags).font(type_::BODY).color(tok::accent(0, true)));

    if !c.sector.is_empty() {
        panel = panel.child(field("Sectors", c.sector.join(", ")));
    }
    if let Some(w) = &c.website {
        panel = panel.child(field("Website", w.clone()));
    }
    if let Some(u) = &c.careers_url {
        panel = panel.child(field("Careers", u.clone()));
    }
    if let Some(e) = &c.apply_email {
        panel = panel.child(field("Apply", e.clone()));
    }
    if let Some(n) = &c.attachment_notes {
        panel = panel.child(field("Attachment notes", n.clone()));
    }
    if let Some(docs) = &c.docs_required {
        if !docs.is_empty() {
            panel = panel.child(field("Docs required", docs.join("; ")));
        }
    }
    if let Some(n) = &c.notes {
        panel = panel.child(field("Notes", n.clone()));
    }
    if !c.sources.is_empty() {
        panel = panel.child(field("Sources", c.sources.join("  ")));
    }
    if let Some(lv) = &c.last_verified {
        panel = panel.child(
            text(format!("last verified {lv}"))
                .font(type_::LABEL)
                .color(t.text_secondary),
        );
    }

    col()
        .h_full()
        .min_h(0.0)
        .fill(t.bg)
        .child(
            col()
                .key("detail-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(panel),
        )
}

// ---------- dashboard ----------

fn dashboard_view(s: &State) -> El {
    let t = tok::theme(true);
    let db = &s.db;
    let unknown_attach = db
        .companies
        .iter()
        .filter(|c| c.offers_attachment.is_none())
        .count();
    let unknown_intern = db
        .companies
        .iter()
        .filter(|c| c.offers_internship.is_none())
        .count();
    let max_cat = CATEGORIES
        .iter()
        .filter(|c| **c != ALL)
        .map(|c| cat_count(db, c))
        .max()
        .unwrap_or(1)
        .max(1);

    let mut bars = col().gap(8.0);
    for cat in CATEGORIES.iter().filter(|c| **c != ALL) {
        let n = cat_count(db, cat);
        let w = (300.0 * n as f32 / max_cat as f32).max(4.0);
        bars = bars.child(
            row()
                .w_full()
                .gap(10.0)
                .child(text(*cat).font(type_::LABEL).color(t.text).w(120.0))
                .child(
                    el()
                        .w(w)
                        .h(10.0)
                        .radius(5.0)
                        .fill(tok::accent(0, true)),
                )
                .child(
                    text(n.to_string())
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ),
        );
    }

    let mut locs = col().gap(6.0);
    for (loc, n) in top_locations(db) {
        locs = locs.child(
            row()
                .w_full()
                .child(text(loc).font(type_::BODY).color(t.text))
                .child(el().grow(1.0))
                .child(text(n.to_string()).font(type_::BODY).color(t.text_secondary)),
        );
    }

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .padding(20.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .gap(16.0)
                .padding(24.0)
                .radius(18.0)
                .gradient(oklch(0.30, 0.06, 255.0), oklch(0.22, 0.04, 285.0))
                .border(1.0, Color::WHITE.alpha(0.08))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(10.0)
                        .child(
                            el()
                                .px(10.0)
                                .padding(5.0)
                                .radius(999.0)
                                .fill(Color::WHITE.alpha(0.10))
                                .border(1.0, Color::WHITE.alpha(0.08))
                                .child(
                                    text("SEEK \u{00b7} BOTSWANA TECH OPPORTUNITIES")
                                        .font(TextStyle::new(11.0, 700.0).tracking(0.4))
                                        .color(oklch(0.86, 0.04, 250.0)),
                                ),
                        )
                        .child(
                            text("Find the attachment\nthat gets you in.")
                                .font(TextStyle::new(34.0, 720.0))
                                .color(Color::WHITE),
                        )
                        .child(
                            text(format!(
                                "Search {} companies across telecoms, banking, government, IT services and startups. {} verified sources, with gaps marked honestly.",
                                db.companies.len(),
                                db.companies.iter().filter(|c| c.verified).count()
                            ))
                            .font(TextStyle::new(14.0, 420.0).lh(20.0))
                            .color(Color::WHITE.alpha(0.78)),
                        )
                        .child(
                            row()
                                .gap(8.0)
                                .child(
                                    chip("attachment-ready", false, "quick-attach").on_press(
                                        |st: &mut State| {
                                            st.mode = Mode::Browse;
                                            st.category = ALL;
                                            st.attachment_only = true;
                                            st.internship_only = false;
                                            st.verified_only = false;
                                            st.page = 0;
                                        },
                                    ),
                                )
                                .child(
                                    chip("verified only", false, "quick-verified").on_press(
                                        |st: &mut State| {
                                            st.mode = Mode::Browse;
                                            st.category = ALL;
                                            st.attachment_only = false;
                                            st.internship_only = false;
                                            st.verified_only = true;
                                            st.page = 0;
                                        },
                                    ),
                                )
                                .child(
                                    chip("gov & parastatal", false, "quick-gov").on_press(
                                        |st: &mut State| {
                                            st.mode = Mode::Browse;
                                            st.category = "gov-parastatal";
                                            st.attachment_only = false;
                                            st.internship_only = false;
                                            st.verified_only = false;
                                            st.page = 0;
                                        },
                                    ),
                                ),
                        ),
                )
                .child(
                    col()
                        .w(220.0)
                        .gap(10.0)
                        .padding(16.0)
                        .radius(14.0)
                        .fill(Color::WHITE.alpha(0.06))
                        .border(1.0, Color::WHITE.alpha(0.08))
                        .child(
                            text("AT A GLANCE")
                                .font(type_::SECTION)
                                .color(Color::WHITE.alpha(0.62)),
                        )
                        .child(
                            text(db.companies.len().to_string())
                                .font(TextStyle::new(38.0, 720.0))
                                .color(Color::WHITE),
                        )
                        .child(
                            text("companies tracked")
                                .font(type_::LABEL)
                                .color(Color::WHITE.alpha(0.72)),
                        )
                        .child(divider())
                        .child(
                            text(format!(
                                "{} verified \u{00b7} {} with attachment info",
                                db.companies.iter().filter(|c| c.verified).count(),
                                db.companies.iter().filter(|c| c.offers_attachment == Some(true)).count()
                            ))
                            .font(type_::LABEL)
                            .color(Color::WHITE.alpha(0.72)),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(stat_card("companies", db.companies.len().to_string()))
                .child(stat_card(
                    "verified",
                    db.companies.iter().filter(|c| c.verified).count().to_string(),
                ))
                .child(stat_card(
                    "attachment",
                    db.companies
                        .iter()
                        .filter(|c| c.offers_attachment == Some(true))
                        .count()
                        .to_string(),
                ))
                .child(stat_card(
                    "internship",
                    db.companies
                        .iter()
                        .filter(|c| c.offers_internship == Some(true))
                        .count()
                        .to_string(),
                ))
                .child(stat_card(
                    "citizens-only",
                    db.companies
                        .iter()
                        .filter(|c| c.citizens_only == Some(true))
                        .count()
                        .to_string(),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(10.0)
                        .padding(16.0)
                        .radius(12.0)
                        .fill(t.card)
                        .child(section("Coverage by category"))
                        .child(bars),
                )
                .child(
                    col()
                        .w(300.0)
                        .gap(10.0)
                        .padding(16.0)
                        .radius(12.0)
                        .fill(t.card)
                        .child(section("Top locations"))
                        .child(locs),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .padding(16.0)
                .radius(12.0)
                .fill(t.card)
                .child(section("How to read this data"))
                .child(
                    text(format!(
                        "\u{2022} verified = sourced from a public page, not a guarantee of an open vacancy.\n\u{2022} {unknown_attach} companies have no attachment status recorded and {unknown_intern} have no internship status \u{2014} unknown \u{2260} no.\n\u{2022} Links were last checked {}; re-check from Research before relying on them.",
                        db.last_verified
                    ))
                    .font(type_::BODY)
                    .color(t.text_secondary),
                ),
        )
}

// ---------- research ----------

fn research_view(s: &State) -> El {
    let t = tok::theme(true);
    let db = &s.db;
    let h = health(db);
    let verified = db.companies.iter().filter(|c| c.verified).count();
    let age = match h.stale_days {
        Some(0) => "today".to_string(),
        Some(n) if n > 0 => format!("{n} days ago"),
        Some(n) => format!("{} days in the future", -n),
        None => "unknown".to_string(),
    };
    let freshness = match h.stale_days {
        Some(0..=30) => ("Fresh", oklch(0.72, 0.16, 155.0)),
        Some(31..=90) => ("Aging", oklch(0.78, 0.14, 80.0)),
        Some(_) => ("Stale", oklch(0.68, 0.18, 28.0)),
        None => ("Unknown", t.text_secondary),
    };

    let stats = row()
        .w_full()
        .gap(10.0)
        .child(stat_card("Companies", db.companies.len().to_string()))
        .child(stat_card("Verified", verified.to_string()))
        .child(stat_card("Links audited", s.audit.total.to_string()))
        .child(stat_card("Dataset age", age.clone()));

    let dataset = col()
        .w_full()
        .gap(10.0)
        .padding(18.0)
        .radius(14.0)
        .fill(t.card)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(col().grow(1.0).gap(2.0).child(section("Dataset")).child(
                    text("Reload the local JSON, audit live links, and track what still needs verification.")
                        .font(type_::LABEL)
                        .color(t.text_secondary),
                ))
                .child(
                    el()
                        .px(10.0)
                        .padding(5.0)
                        .radius(999.0)
                        .fill(freshness.1.alpha(0.18))
                        .child(text(freshness.0).font(type_::LABEL).color(freshness.1)),
                ),
        )
        .child(field(
            "Source",
            s.data_path
                .clone()
                .unwrap_or_else(|| "bundled companies.json".into()),
        ))
        .child(field("Last verified", format!("{} ({age})", db.last_verified)))
        .child(field(
            "Coverage",
            format!(
                "{} companies \u{00b7} {} verified \u{00b7} {} unverified names \u{00b7} {} portals \u{00b7} {} programmes",
                db.companies.len(),
                verified,
                db.unverified_names.len(),
                db.portals.len(),
                db.government_programs.len()
            ),
        ))
        .child(
            row()
                .gap(8.0)
                .child(
                    chip("Reload from disk", false, "research-reload").on_press(
                        |st: &mut State| match data::load_from_disk() {
                            Ok((db, path)) => {
                                st.db = db;
                                st.data_path = Some(path.clone());
                                st.notice = Some(format!("Reloaded dataset from {path}"));
                            }
                            Err(e) => st.notice = Some(format!("Reload failed: {e}")),
                        },
                    ),
                )
                .child(
                    chip("Audit all links", false, "research-audit").on_press(|st: &mut State| {
                        st.notice = Some("Auditing links\u{2026} this can take ~30 seconds.".into());
                        let audit = run_audit(&st.db);
                        if audit.total == 0 {
                            st.notice = Some("No links to audit.".into());
                            return;
                        }
                        save_audit(&audit);
                        st.notice = Some(format!(
                            "Audited {} links: {} ok, {} blocked, {} unreachable, {} error. Saved to {AUDIT_FILE}.",
                            audit.total, audit.ok, audit.blocked, audit.unreachable, audit.error
                        ));
                        st.audit = audit;
                    }),
                ),
        )
        .child(
            text("Audit uses curl (12 workers). Reachable \u{2260} verified; blocked usually means bot protection; unreachable from this machine \u{2260} dead site.")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );

    let dup_label = if h.duplicate_slugs.is_empty() {
        "none".to_string()
    } else {
        h.duplicate_slugs.join(", ")
    };
    let health_card = col()
        .w_full()
        .gap(8.0)
        .padding(18.0)
        .radius(14.0)
        .fill(t.card)
        .key("health-card")
        .child(section("Data health"))
        .child(
            text("Gaps in the dataset, not facts about companies. Unknown is not \u{201c}no\u{201d}.")
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
        .child(divider())
        .child(health_row("Duplicate slugs", dup_label))
        .child(health_row("Missing website", h.missing_website.to_string()))
        .child(health_row("Missing careers page", h.missing_careers.to_string()))
        .child(health_row(
            "Attachment status unknown",
            h.unknown_attachment.to_string(),
        ))
        .child(health_row(
            "Internship status unknown",
            h.unknown_internship.to_string(),
        ))
        .child(health_row("Malformed URLs", h.bad_urls.to_string()));

    let mut body = col()
        .w_full()
        .gap(16.0)
        .child(stats)
        .child(dataset)
        .child(health_card);

    if let Some(n) = &s.notice {
        body = body.child(
            col()
                .w_full()
                .padding(12.0)
                .radius(10.0)
                .fill(tok::accent(0, true).alpha(0.12))
                .border(1.0, tok::accent(0, true).alpha(0.25))
                .child(text(n.clone()).font(type_::BODY).color(t.text)),
        );
    }

    if s.audit.total > 0 {
        let filters = ["all", "ok", "blocked", "unreachable", "error"];
        let filter_row = row().gap(6.0).children(filters.iter().map(|f| {
            let filter_val = *f;
            let key = format!("audit-filter-{filter_val}");
            let active = s.audit_filter == filter_val;
            let label = match filter_val {
                "all" => format!("All ({})", s.audit.total),
                "ok" => format!("OK ({})", s.audit.ok),
                "blocked" => format!("Blocked ({})", s.audit.blocked),
                "unreachable" => format!("Unreachable ({})", s.audit.unreachable),
                _ => format!("Error ({})", s.audit.error),
            };
            chip(&label, active, &key).on_press(move |st: &mut State| st.audit_filter = filter_val)
        }));

        let filtered: Vec<&LinkCheck> = s
            .audit
            .results
            .iter()
            .filter(|r| s.audit_filter == "all" || r.status == s.audit_filter)
            .collect();
        let shown = filtered.len().min(60);
        let mut results_list = col().gap(6.0);
        for (i, r) in filtered.iter().take(shown).enumerate() {
            let url = r.url.clone();
            let key = format!("audit-open-{i}");
            results_list = results_list.child(
                row()
                    .w_full()
                    .gap(10.0)
                    .padding(10.0)
                    .radius(10.0)
                    .fill(t.bg)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                row()
                                    .gap(8.0)
                                    .child(text(r.name.clone()).font(type_::BODY).color(t.text))
                                    .child(
                                        text(r.kind.clone())
                                            .font(type_::LABEL)
                                            .color(t.text_secondary),
                                    ),
                            )
                            .child(
                                text(r.url.clone())
                                    .font(type_::LABEL)
                                    .color(t.text_secondary),
                            ),
                    )
                    .child(status_pill(&r.status, &r.code))
                    .child(chip("Open", false, &key).on_press(move |_: &mut State| open_url(&url))),
            );
        }
        if filtered.is_empty() {
            results_list = results_list.child(
                text("No results in this filter.")
                    .font(type_::BODY)
                    .color(t.text_secondary),
            );
        }

        body = body.child(
            col()
                .w_full()
                .gap(10.0)
                .padding(18.0)
                .radius(14.0)
                .fill(t.card)
                .key("audit-card")
                .child(
                    row()
                        .w_full()
                        .child(
                            col().grow(1.0).gap(2.0).child(section("Link audit")).child(
                                text(format!("Last run {} \u{00b7} log: {AUDIT_FILE}", s.audit.checked_at))
                                    .font(type_::LABEL)
                                    .color(t.text_secondary),
                            ),
                        )
                        .child(
                            text(format!("{} links", s.audit.total))
                                .font(type_::LABEL)
                                .color(t.text_secondary),
                        ),
                )
                .child(filter_row)
                .child(results_list)
                .child(
                    text(format!(
                        "Showing {shown} of {} filtered results. 2xx/3xx reachable; 403/429 bot-blocked but likely real; 000 unreachable/network; others are HTTP errors.",
                        filtered.len()
                    ))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
                ),
        );
    }

    let summary = db
        .applying
        .get("summary")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    let mut portals = col().gap(8.0);
    for (i, p) in db.portals.iter().enumerate() {
        let kind = {
            let n = p.name.to_lowercase();
            let u = p.url.as_deref().unwrap_or_default().to_lowercase();
            if n.contains("government") || n.contains("dnsi") || u.contains("gov.bw") {
                "Government"
            } else if n.contains("society") || n.contains("csb") || n.contains("bits") {
                "Professional body"
            } else if u.contains("myworkdayjobs") || u.contains("accaglobal") {
                "Company careers"
            } else {
                "Job board"
            }
        };
        let kind_color = match kind {
            "Government" => oklch(0.72, 0.12, 250.0),
            "Professional body" => oklch(0.74, 0.14, 155.0),
            "Company careers" => oklch(0.76, 0.13, 80.0),
            _ => tok::accent(0, true),
        };
        let url = p.url.clone().unwrap_or_else(|| "No URL recorded".into());
        let notes = p.notes.clone().unwrap_or_else(|| {
            match kind {
                "Government" => "Official public-sector vacancy/programme source.".into(),
                "Professional body" => "Professional network; useful for leads and community.".into(),
                "Company careers" => "Direct employer careers portal.".into(),
                _ => "General job board; verify listings before applying.".into(),
            }
        });

        let mut card = col()
            .w_full()
            .gap(8.0)
            .padding(14.0)
            .radius(12.0)
            .fill(t.bg)
            .border(1.0, t.separator)
            .child(
                row()
                    .w_full()
                    .gap(10.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(text(p.name.clone()).font(TextStyle::new(14.0, 600.0)).color(t.text))
                            .child(text(notes).font(type_::LABEL).color(t.text_secondary)),
                    )
                    .child(
                        el()
                            .px(8.0)
                            .padding(4.0)
                            .radius(999.0)
                            .fill(kind_color.alpha(0.16))
                            .child(text(kind).font(type_::LABEL).color(kind_color)),
                    ),
            )
            .child(
                text(url.clone())
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );

        if let Some(u) = p.url.clone() {
            let key = format!("portal-open-{i}");
            card = card.child(
                row()
                    .gap(8.0)
                    .child(chip("Open portal", false, &key).on_press(move |_: &mut State| open_url(&u))),
            );
        } else {
            card = card.child(
                text("No link available in dataset.")
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
        portals = portals.child(card);
    }

    let mut programs = col().gap(10.0);
    for p in &db.government_programs {
        let name = jstr(p, "name").unwrap_or_else(|| "Programme".into());
        let mut card = col()
            .w_full()
            .gap(4.0)
            .padding(12.0)
            .radius(10.0)
            .fill(t.card)
            .child(text(name).font(type_::BODY).color(t.text));
        if let Some(op) = jstr(p, "operator") {
            card = card.child(text(op).font(type_::LABEL).color(t.text_secondary));
        }
        if let Some(e) = jstr(p, "eligible") {
            card = card.child(
                text(format!("Eligible: {e}"))
                    .font(type_::LABEL)
                    .color(t.text),
            );
        }
        if let Some(d) = jstr(p, "duration") {
            card = card.child(
                text(format!("Duration: {d}"))
                    .font(type_::LABEL)
                    .color(t.text),
            );
        }
        if let Some(a) = p.get("allowanceBWP").and_then(|x| x.as_u64()) {
            card = card.child(
                text(format!("Allowance: P{a}/month"))
                    .font(type_::LABEL)
                    .color(t.text),
            );
        }
        if let Some(a) = jstr(p, "apply") {
            card = card.child(
                text(format!("Apply: {a}"))
                    .font(type_::LABEL)
                    .color(t.text_secondary),
            );
        }
        programs = programs.child(card);
    }

    body = body
        .child(
            col()
                .w_full()
                .gap(8.0)
                .padding(16.0)
                .radius(12.0)
                .fill(t.card)
                .child(section("Applying in Botswana"))
                .child(text(summary).font(type_::BODY).color(t.text)),
        )
        .child(
            col()
                .w_full()
                .gap(10.0)
                .padding(18.0)
                .radius(14.0)
                .fill(t.card)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(section("Job portals"))
                                .child(
                                    text("Trusted places to check for new postings. Open a portal, search for attachment/internship roles, and verify details on the employer site.")
                                        .font(type_::LABEL)
                                        .color(t.text_secondary),
                                ),
                        )
                        .child(
                            el()
                                .px(10.0)
                                .padding(5.0)
                                .radius(999.0)
                                .fill(tok::accent(0, true).alpha(0.14))
                                .child(
                                    text(format!("{} portals", db.portals.len()))
                                        .font(type_::LABEL)
                                        .color(tok::accent(0, true)),
                                ),
                        ),
                )
                .child(portals),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .padding(16.0)
                .radius(12.0)
                .fill(t.card)
                .child(section("Government programmes"))
                .child(programs),
        );

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .padding(20.0)
        .child(body)
}

// ---------- view ----------

fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let main = match s.mode {
        Mode::Browse => browse_view(s),
        Mode::Dashboard => dashboard_view(s),
        Mode::Research => research_view(s),
    };
    row()
        .w_full()
        .h_full()
        .fill(t.bg)
        .child(sidebar(s))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .fill(t.bg)
                .child(header(s))
                .child(main),
        )
}

fn main() {
    rune::run(AppSpec::<State>::new(
        "Seek",
        (1100.0, 760.0),
        State::default,
        view,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn rt() -> Runtime<State> {
        Runtime::new(State::default(), view, (1100.0, 760.0), Env::new(true, 1.0))
    }

    #[test]
    fn app_renders_with_full_dataset() {
        let mut rt = rt();
        rt.frame(0.0);
        assert!(rt.find("search").is_some(), "search box renders");
        assert!(rt.find("company-4teck-it").is_some(), "a known company renders");
        assert!(rt.find("list-scroll").is_some(), "list has a scroll viewport");
        assert!(rt.state.db.companies.len() >= 150);
    }

    #[test]
    fn category_filter_narrows_results() {
        let mut rt = rt();
        rt.frame(0.0);
        let all = rt.state.filtered().len();
        // simulate pressing the "bank" category chip
        let (x, y) = rt.find("cat-bank").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        let banks = rt.state.filtered().len();
        assert!(banks < all && banks > 0);
        assert!(rt.state.filtered().iter().all(|c| c.category == "bank"));
    }

    #[test]
    fn attachment_only_filter() {
        let mut rt = rt();
        rt.frame(0.0);
        let (x, y) = rt.find("f-attachment").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt
            .state
            .filtered()
            .iter()
            .all(|c| c.offers_attachment == Some(true)));
    }

    #[test]
    fn selecting_company_shows_detail() {
        let mut rt = rt();
        rt.frame(0.0);
        let (x, y) = rt.find("company-4teck-it").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.selected.as_deref(), Some("4teck-it"));
    }

    #[test]
    fn query_filter_matches() {
        let mut rt = rt();
        rt.frame(0.0);
        rt.state.query.text = "orange".to_string();
        rt.frame(0.0);
        let results = rt.state.filtered();
        assert!(!results.is_empty());
        assert!(results.iter().all(|c| c.matches("orange")));
    }

    #[test]
    fn navigation_switches_modes() {
        let mut rt = rt();
        rt.frame(0.0);
        let (x, y) = rt.find("nav-dashboard").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.mode, Mode::Dashboard);
        assert!(rt.find("quick-attach").is_some());

        let (x, y) = rt.find("nav-research").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.mode, Mode::Research);
        assert!(rt.find("research-reload").is_some());
    }

    #[test]
    fn pager_moves_page() {
        let mut rt = rt();
        rt.frame(0.0);
        let (x, y) = rt.find("next").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert_eq!(rt.state.page, 1);
    }

    #[test]
    fn link_status_classification() {
        assert_eq!(check_status("200"), "ok");
        assert_eq!(check_status("301"), "ok");
        assert_eq!(check_status("403"), "blocked");
        assert_eq!(check_status("429"), "blocked");
        assert_eq!(check_status("000"), "unreachable");
        assert_eq!(check_status("500"), "error");
    }

    #[test]
    fn civil_date_math_is_correct() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1) - days_from_civil(2000, 2, 28), 2);
        assert_eq!(days_from_civil(2026, 11, 26) - days_from_civil(2026, 11, 25), 1);
        assert_eq!(parse_ymd("2026-11-26"), Some((2026, 11, 26)));
        assert_eq!(parse_ymd("not-a-date"), None);
    }

    #[test]
    fn audit_tally_counts_each_status() {
        let mk = |status: &str| LinkCheck {
            name: "x".into(),
            url: "https://example.com".into(),
            kind: "site".into(),
            status: status.into(),
            code: "200".into(),
        };
        let results = vec![
            mk("ok"),
            mk("ok"),
            mk("blocked"),
            mk("unreachable"),
            mk("error"),
        ];
        assert_eq!(tally(&results), (2, 1, 1, 1));
    }

    #[test]
    fn health_reflects_dataset_gaps() {
        let db = data::load();
        let h = health(&db);
        assert!(h.missing_website > 0, "some companies lack websites");
        assert!(h.unknown_attachment > 0, "unknown attachment status exists");
        assert!(h.unknown_internship > 0, "unknown internship status exists");
        assert_eq!(h.bad_urls, 0, "all recorded URLs start with http");
    }

    #[test]
    fn research_shows_health_and_controls() {
        let mut rt = rt();
        rt.frame(0.0);
        let (x, y) = rt.find("nav-research").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
        assert!(rt.find("health-card").is_some());
        assert!(rt.find("research-audit").is_some());
        assert!(rt.find("portal-open-0").is_some());
    }

    #[test]
    fn audit_card_renders_when_results_exist() {
        let mut rt = rt();
        rt.state.mode = Mode::Research;
        rt.state.audit = Audit {
            checked_at: "2026-11-26T00:00:00Z".into(),
            total: 1,
            ok: 1,
            results: vec![LinkCheck {
                name: "Example".into(),
                url: "https://example.com".into(),
                kind: "site".into(),
                status: "ok".into(),
                code: "200".into(),
            }],
            ..Default::default()
        };
        rt.frame(0.0);
        assert!(rt.find("audit-card").is_some());
    }
}
