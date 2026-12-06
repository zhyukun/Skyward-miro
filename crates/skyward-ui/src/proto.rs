//! The toolbox's browser and file manager, laid out several ways at once so
//! one can be picked by eye: three takes on a browser and three on a file
//! manager, each opened from its own entry in the toolbox. They show what
//! the chosen page will look like; the one kept is built out in `pages`.

use crate::app::{own, Action, FileKind, Frame, Hit, Screen};
use crate::canvas::Canvas;
use crate::color::Rgba;
use crate::fmt;
use crate::font::{Face, Fonts};
use crate::geom::Rect;
use crate::icons::{self, Icon};
use crate::lang::{Lang, Text};
use crate::pages::{Band, Ctx};
use crate::theme::{Metrics, Theme};
use crate::widgets::{self, Row};

const BLUE: Rgba = Rgba::rgb(0x34, 0x82, 0xff);
const GREEN: Rgba = Rgba::rgb(0x1d, 0xcd, 0x3a);
const PURPLE: Rgba = Rgba::rgb(0x77, 0x67, 0xf9);
const SLATE: Rgba = Rgba::rgb(0x8c, 0x9d, 0xb0);
const ORANGE: Rgba = Rgba::rgb(0xff, 0x69, 0x00);
const RED: Rgba = Rgba::rgb(0xfa, 0x38, 0x2e);

pub const BROWSER_MIN: Text = own("浏览器 · 极简", "瀏覽器 · 極簡", "Browser · Minimal");
pub const BROWSER_READER: Text = own("浏览器 · 阅读", "瀏覽器 · 閱讀", "Browser · Reader");
pub const BROWSER_TABS: Text = own("浏览器 · 多标签", "瀏覽器 · 多分頁", "Browser · Tabs");
pub const BROWSER_LISTS: Text = own("浏览器 · 书签与历史", "瀏覽器 · 書籤與歷史", "Browser · Bookmarks and history");
pub const BROWSER_MENU: Text = own("浏览器 · 菜单", "瀏覽器 · 選單", "Browser · Menu");
pub const BROWSER_INFO: Text = own("浏览器 · 页面信息", "瀏覽器 · 頁面資訊", "Browser · Page info");
pub const BROWSER_LOOK: Text = own("浏览器 · 外观", "瀏覽器 · 外觀", "Browser · Look");
pub const BROWSER_SETTINGS: Text = own("浏览器 · 设置", "瀏覽器 · 設定", "Browser · Settings");
pub const FILES_TWIN: Text = own("文件管理 · 双栏", "檔案管理 · 雙欄", "Files · Two panes");
pub const FILES_LIST: Text = own("文件管理 · 单栏", "檔案管理 · 單欄", "Files · One list");
pub const FILES_GRID: Text = own("文件管理 · 网格", "檔案管理 · 網格", "Files · Grid");

const ADDRESS: Text = own("输入网址或搜索", "輸入網址或搜尋", "Address or search");
const SHORTCUTS: Text = own("常用", "常用", "Frequent");
const BOOKMARKS: Text = own("书签", "書籤", "Bookmarks");
const EMPTY: Text = own(
    "照 Via 的样子排：顶上一条地址和四个键，常用入口占中间，五个键钉在底下。",
    "照 Via 的樣子排：頂上一條地址和四個鍵，常用入口佔中間，五個鍵釘在底下。",
    "Laid out the way Via does it: an address and four keys on top, the frequent entries in the middle, five keys pinned to the bottom.",
);
const ARTICLE_TITLE: Text = own("在恢复模式里读一页东西", "在復原模式裡讀一頁東西", "Reading a page while the phone is in recovery");
const FOLDER: Text = own("文件夹", "資料夾", "Folder");
const ITEMS: Text = own("项", "項", "items");
const INTERNAL: Text = own("内部存储", "內部儲存", "Internal");
const TAB_ONE: Text = own("Skyward", "Skyward", "Skyward");
const TAB_TWO: Text = own("文档", "文件", "Docs");
const PASTE: Text = own("粘贴", "貼上", "Paste");

const BODY: [Text; 5] = [
    own(
        "恢复模式里的界面从来不给人看网页，这里也一样：这一版只把读文章该有的排法摆出来，正文多宽、行距多少、翻页的点在哪里。",
        "復原模式裡的介面從來不給人看網頁，這裡也一樣：這一版只把讀文章該有的排法擺出來，正文多寬、行距多少、翻頁的點在哪裡。",
        "A recovery has never shown anyone a web page, and this one is no different: what this take sets out is the shape of reading; how wide the text runs, how far apart the lines sit, where a tap turns the page.",
    ),
    own(
        "行与行之间留得开，一屏能看清十三四行，再密就该眯眼了。",
        "行與行之間留得開，一屏能看清十三四行，再密就該瞇眼了。",
        "The lines are set apart enough that thirteen or fourteen fit on a screen; any closer and the eye works to read them.",
    ),
    own(
        "左右两条窄带不是装饰：点左边往回翻，点右边往前翻，看过的地方不用再拉。",
        "左右兩條窄帶不是裝飾：點左邊往回翻，點右邊往前翻，看過的地方不用再拉。",
        "The two narrow strips at the sides are not decoration: a tap on the left goes back a page, one on the right goes on, and nothing has to be dragged.",
    ),
    own(
        "真要把网页画出来，方法只有一个：把系统的 WebView 借过来用。借不到的时候，这一页就是一张说明。",
        "真要把網頁畫出來，方法只有一個：把系統的 WebView 借過來用。借不到的時候，這一頁就是一張說明。",
        "To actually draw a page there is one way: borrow the system's WebView. Where it cannot be borrowed, this page is a note and nothing more.",
    ),
    own(
        "字号、行距、边距都按读数来，换台手机也不会挤成一团。",
        "字號、行距、邊距都按讀數來，換台手機也不會擠成一團。",
        "Sizes, line heights and margins all come from the device's readings, so another phone will not squeeze them together.",
    ),
];

/// A canvas the size of the screen, in the colour of a page.
fn sheet(cx: &Ctx) -> Canvas {
    let (w, h, bg) = (cx.t.m.w, cx.t.m.h, cx.t.pal.bg);
    let Band { rows, cols } = cx.band.unwrap_or(Band { rows: (0, h), cols: (0, w) });
    Canvas::band(w, h, rows.0..rows.1, cols.0..cols.1, bg)
}

/// One entry of a folder, as these pages list it: its name, the line under
/// it, and whether it is a folder.
struct Item {
    name: String,
    detail: String,
    folder: bool,
}

/// The entries the pages list: the folder the file manager holds, taken in
/// as they come, or a stand-in when that folder is empty or unread.
fn items(cx: &Ctx, most: usize) -> Vec<Item> {
    let l = cx.state.lang;
    if let Ok(entries) = &cx.state.files.entries {
        if !entries.is_empty() {
            return entries
                .iter()
                .take(most)
                .map(|e| Item {
                    name: e.name.clone(),
                    detail: match &e.kind {
                        FileKind::Folder { items: Some(n) } => format!("{n} {}", l.pick(ITEMS)),
                        FileKind::Folder { items: None } => l.pick(FOLDER).to_string(),
                        _ => fmt::bytes(e.size),
                    },
                    folder: matches!(e.kind, FileKind::Folder { .. } | FileKind::Link { folder: true, .. }),
                })
                .collect();
        }
    }
    let names: [(&str, bool); 8] = [
        ("Download", true),
        ("MIUI", true),
        ("Android", true),
        ("boot.img", false),
        ("system.img", false),
        ("super.img", false),
        ("twrp-3.7.1-miro.img", false),
        ("2026-12-06-backup", true),
    ];
    names
        .iter()
        .take(most)
        .enumerate()
        .map(|(k, (name, folder))| Item {
            name: (*name).to_string(),
            detail: if *folder { format!("{} {}", 3 + k * 4, l.pick(ITEMS)) } else { fmt::bytes(64 << 20) },
            folder: *folder,
        })
        .collect()
}

/// A chevron pointing left, its tip at (`tip`, `cy`).
fn chevron_left(c: &mut Canvas, t: &Theme, tip: f32, cy: f32, reach: f32, ink: Rgba) {
    let sw = t.m.dp(1.9);
    c.line(tip, cy, tip + reach, cy - reach * 0.85, sw, ink);
    c.line(tip, cy, tip + reach, cy + reach * 0.85, sw, ink);
}

/// A chevron pointing right, its tip at (`tip`, `cy`).
fn chevron_right(c: &mut Canvas, t: &Theme, tip: f32, cy: f32, reach: f32, ink: Rgba) {
    let sw = t.m.dp(1.9);
    c.line(tip, cy, tip - reach, cy - reach * 0.85, sw, ink);
    c.line(tip, cy, tip - reach, cy + reach * 0.85, sw, ink);
}

/// The `<` at the top left of one of these pages, and what going back means
/// there, in the room `h` tall that starts at `top`.
fn back(c: &mut Canvas, t: &Theme, top: f32, h: f32, out: &mut Vec<Hit>) {
    let m = &t.m;
    let (x, cy) = (m.margin + m.dp(6.0), top + h / 2.0);
    chevron_left(c, t, x, cy, m.dp(7.0), t.pal.text);
    out.push(Hit { rect: Rect::new(m.margin, top, m.dp(40.0), h), action: Action::Back });
}

/// A hairline across the page, `y` down it, from `from` to `to`.
fn hairline(c: &mut Canvas, y: f32, from: f32, to: f32, ink: Rgba) {
    c.fill_rect(from, y, (to - from).max(1.0), 1.0, ink);
}

/// Where a page's own top bar starts: the row the shell keeps its back
/// chevron in, so that a page without a title does not begin below a gap
/// the size of one.
fn head_top(m: &Metrics) -> f32 {
    m.back_cy - m.dp(26.0)
}

/// `text` cut down to what fits in `max_w` at `px`, with an ellipsis when it
/// had to be cut; a tile's name should grow small no further than this.
fn clip(c: &Canvas, face: &Face, text: &str, px: f32, max_w: f32) -> String {
    if c.text_width(face, text, px) <= max_w {
        return text.to_string();
    }
    let dot = c.text_width(face, "…", px);
    let mut out = String::new();
    for ch in text.chars() {
        let mut next = out.clone();
        next.push(ch);
        if c.text_width(face, &next, px) + dot > max_w {
            break;
        }
        out = next;
    }
    out.push('…');
    out
}

/// One key of a bottom bar: its icon, and the word under it.
struct Key {
    icon: Icon,
    label: Text,
}

/// The bar of keys held at the bottom of the screen, as a browser's is: the
/// icons in a row, each over its word, over a hairline and the card colour.
fn key_bar(c: &mut Canvas, t: &Theme, f: &Fonts, l: Lang, keys: &[Key], out: &mut Vec<Hit>) {
    let m = &t.m;
    let h = m.dp(52.0);
    let top = m.h as f32 - h;
    c.fill_rect(0.0, top, m.w as f32, h, t.pal.card);
    hairline(c, top, 0.0, m.w as f32, t.pal.track);
    let step = m.w as f32 / keys.len() as f32;
    for (k, key) in keys.iter().enumerate() {
        let cx = step * (k as f32 + 0.5);
        icons::glyph(c, key.icon, cx, top + m.dp(17.0), m.dp(20.0), t.pal.text);
        c.text_center_in(&f.body, l.pick(key.label), cx, top + m.dp(37.0), m.dp(9.5), t.pal.subtitle, step - m.dp(6.0));
        out.push(Hit { rect: Rect::new(step * k as f32, top, step, h), action: Action::Open(Screen::Toolbox) });
    }
}

/// A capsule holding what would be typed in a browser's address bar.
fn address(c: &mut Canvas, t: &Theme, f: &Fonts, l: Lang, r: Rect) {
    c.fill_round_rect(r.x, r.y, r.w, r.h, r.h / 2.0, t.pal.search);
    let pad = t.m.dp(14.0);
    c.text_vc(&f.body, l.pick(ADDRESS), r.x + pad, r.y + r.h / 2.0, t.m.dp(13.0), t.pal.placeholder, Some(r.w - pad * 2.0));
}

/// A tile of the start page: a coloured icon and a name after it.
fn shortcut(c: &mut Canvas, t: &Theme, f: &Fonts, colour: Rgba, icon: Icon, name: &str, r: Rect) {
    let m = &t.m;
    c.fill_round_rect(r.x, r.y, r.w, r.h, m.dp(14.0), t.pal.card);
    icons::tile(c, t, r.x + m.dp(12.0), r.y + r.h / 2.0 - m.icon / 2.0, colour, icon);
    let tx = r.x + m.dp(12.0) + m.icon + m.dp(12.0);
    c.text_vc(&f.heading, name, tx, r.y + r.h / 2.0, m.row_title_px, t.pal.text, Some(r.x + r.w - m.dp(10.0) - tx));
}

/// Candidate A, a browser as Via lays one out: the address on top with its
/// icons, the start page under it, five keys along the bottom.
pub fn browser_min(cx: &Ctx) -> Frame {
    let (t, f, l) = (cx.t, cx.f, cx.state.lang);
    let m = &t.m;
    let mut c = sheet(cx);
    let mut out = Vec::new();
    let top = head_top(m);
    let bar = m.dp(54.0);
    back(&mut c, t, top, bar, &mut out);
    let four = m.dp(36.0);
    let left = m.margin + m.dp(34.0);
    let right = m.w as f32 - m.margin - four * 4.4;
    let capsule = Rect::new(left, top + m.dp(9.0), right - left, m.dp(36.0));
    address(&mut c, t, f, l, capsule);
    out.push(Hit { rect: capsule, action: Action::Open(Screen::BrowserMin) });
    for (k, icon) in [Icon::Restore, Icon::Log, Icon::Layers, Icon::More].into_iter().enumerate() {
        let cx_ = right + four * (k as f32 + 0.5) + m.dp(2.0);
        icons::glyph(&mut c, icon, cx_, top + bar / 2.0, m.dp(21.0), t.pal.text);
    }
    let mut y = top + bar + m.dp(14.0);
    y = widgets::section_first(&mut c, t, f, y, l.pick(SHORTCUTS));
    let gap = m.dp(10.0);
    let cell = (m.w as f32 - m.margin * 2.0 - gap) / 2.0;
    let tall = m.dp(62.0);
    let tiles: [(Rgba, Icon, Text); 8] = [
        (BLUE, Icon::Globe, own("常用网站", "常用網站", "Frequent")),
        (GREEN, Icon::Install, own("下载", "下載", "Downloads")),
        (ORANGE, Icon::Folder, own("文件", "檔案", "Files")),
        (PURPLE, Icon::Wlan, own("互传", "互傳", "Share")),
        (SLATE, Icon::Log, own("书签", "書籤", "Bookmarks")),
        (RED, Icon::Gear, own("设置", "設定", "Settings")),
        (BLUE, Icon::Terminal, own("终端", "終端", "Terminal")),
        (PURPLE, Icon::Layers, own("分区", "分區", "Partitions")),
    ];
    for (k, (colour, icon, name)) in tiles.iter().enumerate() {
        let (col, row) = (k % 2, k / 2);
        let r = Rect::new(m.margin + (cell + gap) * col as f32, y + (tall + gap) * row as f32, cell, tall);
        shortcut(&mut c, t, f, *colour, *icon, l.pick(*name), r);
    }
    let under = y + (tall + gap) * 4.0 + m.dp(4.0);
    widgets::footnote(&mut c, t, f, under, l.pick(EMPTY));
    key_bar(
        &mut c,
        t,
        f,
        l,
        &[
            Key { icon: Icon::Restore, label: own("后退", "後退", "Back") },
            Key { icon: Icon::Restore, label: own("前进", "前進", "Next") },
            Key { icon: Icon::Globe, label: own("首页", "首頁", "Home") },
            Key { icon: Icon::Layers, label: own("标签", "分頁", "Tabs") },
            Key { icon: Icon::More, label: own("菜单", "選單", "Menu") },
        ],
        &mut out,
    );
    Frame { back: false, header: false, ..Frame::new(t, c, out, l.pick(BROWSER_MIN), top) }
}

/// Candidate B, a browser as EinkBro lays one out: three icons at the top
/// right, the text of a page filling the screen, a strip at each side.
pub fn browser_reader(cx: &Ctx) -> Frame {
    let (t, f, l) = (cx.t, cx.f, cx.state.lang);
    let m = &t.m;
    let mut c = sheet(cx);
    let mut out = Vec::new();
    let top = head_top(m);
    let bar = m.dp(48.0);
    back(&mut c, t, top, bar, &mut out);
    let room = m.w as f32 - m.margin * 2.0 - m.dp(160.0);
    c.text_vc(&f.heading, l.pick(TAB_ONE), m.margin + m.dp(46.0), top + bar / 2.0, m.dp(15.0), t.pal.text, Some(room));
    for (k, icon) in [Icon::Log, Icon::Layers, Icon::More].into_iter().enumerate() {
        let cx_ = m.w as f32 - m.margin - m.dp(16.0) - m.dp(34.0) * (2.0 - k as f32);
        icons::glyph(&mut c, icon, cx_, top + bar / 2.0, m.dp(20.0), t.pal.text);
    }
    let under = top + bar;
    hairline(&mut c, under, 0.0, m.w as f32, t.pal.track);
    c.fill_rect(0.0, under, m.w as f32 * 0.36, m.dp(2.0), t.pal.accent);
    let left = m.margin + m.dp(10.0);
    let room = m.w as f32 - left * 2.0;
    let mut y = under + m.dp(20.0);
    c.text_top(&f.heading, l.pick(ARTICLE_TITLE), left, y, m.dp(21.0), t.pal.text, Some(room));
    y += m.dp(40.0);
    for line in BODY.iter() {
        y = widgets::paragraph(&mut c, t, f, y, l.pick(*line)) + m.dp(8.0);
    }
    let foot = m.h as f32 - m.dp(52.0);
    let strip = Rect::new(0.0, under, m.dp(26.0), foot - under);
    c.fill_rect(strip.x, strip.y, strip.w, strip.h, t.pal.row_press);
    chevron_left(&mut c, t, strip.x + m.dp(9.0), strip.y + strip.h / 2.0, m.dp(7.0), t.pal.subtitle);
    out.push(Hit { rect: strip, action: Action::Back });
    let strip = Rect::new(m.w as f32 - m.dp(26.0), under, m.dp(26.0), foot - under);
    c.fill_rect(strip.x, strip.y, strip.w, strip.h, t.pal.row_press);
    chevron_right(&mut c, t, strip.x + strip.w - m.dp(9.0), strip.y + strip.h / 2.0, m.dp(7.0), t.pal.subtitle);
    out.push(Hit { rect: strip, action: Action::Open(Screen::Toolbox) });
    key_bar(
        &mut c,
        t,
        f,
        l,
        &[
            Key { icon: Icon::Restore, label: own("后退", "後退", "Back") },
            Key { icon: Icon::Restore, label: own("前进", "前進", "Next") },
            Key { icon: Icon::Globe, label: own("主页", "首頁", "Home") },
            Key { icon: Icon::Layers, label: own("目录", "目錄", "Contents") },
            Key { icon: Icon::More, label: own("菜单", "選單", "Menu") },
        ],
        &mut out,
    );
    Frame { back: false, header: false, ..Frame::new(t, c, out, l.pick(BROWSER_READER), top) }
}

/// Candidate C, a browser as Fulguris lays one out: tabs along the very
/// top, the address under them, the bookmarks below.
pub fn browser_tabs(cx: &Ctx) -> Frame {
    let (t, f, l) = (cx.t, cx.f, cx.state.lang);
    let m = &t.m;
    let mut c = sheet(cx);
    let mut out = Vec::new();
    let top = head_top(m);
    let tabs = m.dp(34.0);
    let wide = (m.w as f32 - m.margin * 2.0 - m.dp(30.0)) / 2.0;
    for (k, name) in [TAB_ONE, TAB_TWO].iter().enumerate() {
        let r = Rect::new(m.margin + (wide + m.dp(6.0)) * k as f32, top + m.dp(8.0), wide - m.dp(8.0), tabs);
        c.fill_round_rect(r.x, r.y, r.w, r.h, m.dp(10.0), if k == 0 { t.pal.card } else { t.pal.search });
        c.text_vc(&f.body, l.pick(*name), r.x + m.dp(12.0), r.y + r.h / 2.0, m.dp(12.5), if k == 0 { t.pal.text } else { t.pal.subtitle }, Some(r.w - m.dp(34.0)));
        if k == 0 {
            let (dx, dy) = (r.x + r.w - m.dp(13.0), r.y + r.h / 2.0);
            let arm = m.dp(3.2);
            c.line(dx - arm, dy - arm, dx + arm, dy + arm, m.dp(1.5), t.pal.subtitle);
            c.line(dx - arm, dy + arm, dx + arm, dy - arm, m.dp(1.5), t.pal.subtitle);
        }
    }
    let plus = Rect::new(m.margin + (wide + m.dp(6.0)) * 2.0 - m.dp(4.0), top + m.dp(8.0), m.dp(26.0), tabs);
    icons::glyph(&mut c, Icon::Install, plus.x + plus.w / 2.0, plus.y + plus.h / 2.0, m.dp(17.0), t.pal.text);
    let row = top + m.dp(50.0);
    let small = m.dp(30.0);
    let capsule = Rect::new(m.margin + small * 2.4, row + m.dp(4.0), m.w as f32 - m.margin * 2.0 - small * 5.0, m.dp(36.0));
    chevron_left(&mut c, t, m.margin + m.dp(8.0), row + m.dp(22.0), m.dp(7.0), t.pal.text);
    chevron_right(&mut c, t, m.margin + small * 1.8, row + m.dp(22.0), m.dp(7.0), t.pal.subtitle);
    icons::glyph(&mut c, Icon::Restore, capsule.x + capsule.w + small * 0.5 + m.dp(4.0), row + m.dp(22.0), m.dp(19.0), t.pal.text);
    address(&mut c, t, f, l, capsule);
    out.push(Hit { rect: capsule, action: Action::Open(Screen::BrowserMin) });
    icons::glyph(&mut c, Icon::More, capsule.x + capsule.w + small * 1.6 + m.dp(4.0), row + m.dp(22.0), m.dp(19.0), t.pal.text);
    let list_top = widgets::section_first(&mut c, t, f, row + m.dp(54.0), l.pick(BOOKMARKS));
    let found = items(cx, 6);
    let rows: Vec<Row> = found.iter().map(|i| Row::new(i.name.as_str()).icon(BLUE, Icon::Globe)).collect();
    widgets::list(&mut c, t, f, list_top, &rows);
    key_bar(
        &mut c,
        t,
        f,
        l,
        &[
            Key { icon: Icon::Restore, label: own("后退", "後退", "Back") },
            Key { icon: Icon::Restore, label: own("前进", "前進", "Next") },
            Key { icon: Icon::Globe, label: own("首页", "首頁", "Home") },
            Key { icon: Icon::Layers, label: own("标签", "分頁", "Tabs") },
            Key { icon: Icon::More, label: own("菜单", "選單", "Menu") },
        ],
        &mut out,
    );
    Frame { back: false, header: false, ..Frame::new(t, c, out, l.pick(BROWSER_TABS), top) }
}

/// One pane of the two-pane file manager: its path along the top, then the
/// rows of its folder.
fn pane(c: &mut Canvas, t: &Theme, f: &Fonts, r: Rect, path: &str, found: &[Item], chosen: Option<usize>) {
    let m = &t.m;
    c.fill_rect(r.x, r.y, r.w, r.h, t.pal.bg);
    let head = m.dp(32.0);
    c.text_vc(&f.body, path, r.x + m.dp(8.0), r.y + head / 2.0, m.dp(12.0), t.pal.subtitle, Some(r.w - m.dp(16.0)));
    hairline(c, r.y + head, r.x, r.x + r.w, t.pal.track);
    let h = m.dp(40.0);
    for (k, item) in found.iter().enumerate() {
        let top = r.y + head + h * k as f32;
        if top + h > r.y + r.h {
            break;
        }
        if chosen == Some(k) {
            c.fill_rect(r.x, top, r.w, h, t.pal.search);
            c.fill_rect(r.x, top, m.dp(3.0), h, t.pal.accent);
        }
        icons::glyph(c, if item.folder { Icon::Folder } else { Icon::Log }, r.x + m.dp(16.0), top + h / 2.0, m.dp(18.0), t.pal.text);
        let tx = r.x + m.dp(30.0);
        let detail_w = c.text_width(&f.body, &item.detail, m.dp(10.5));
        c.text_vc(&f.heading, &item.name, tx, top + h / 2.0, m.dp(13.0), t.pal.text, Some(r.w - (tx - r.x) - detail_w - m.dp(14.0)));
        c.text_vc(&f.body, &item.detail, r.x + r.w - m.dp(8.0) - detail_w, top + h / 2.0, m.dp(10.5), t.pal.subtitle, None);
    }
}

/// Candidate a, a file manager as MT lays one out: two panes, each with its
/// own path and list, and five keys along the bottom.
pub fn files_twin(cx: &Ctx) -> Frame {
    let (t, f, l) = (cx.t, cx.f, cx.state.lang);
    let m = &t.m;
    let mut c = sheet(cx);
    let mut out = Vec::new();
    let top = head_top(m);
    let head = m.dp(44.0);
    back(&mut c, t, top, head, &mut out);
    let body = Rect::new(m.margin, top + head, m.w as f32 - m.margin * 2.0, m.h as f32 - m.dp(52.0) - (top + head) - m.dp(8.0));
    c.fill_round_rect(body.x, body.y, body.w, body.h, m.dp(14.0), t.pal.card);
    let gap = m.dp(1.0);
    let half = (body.w - gap) / 2.0;
    let here = cx.state.files.path.as_str();
    let here = if here.is_empty() || here == "/" { l.pick(INTERNAL) } else { here };
    let found = items(cx, 12);
    let deeper = items(cx, 12);
    let inside = &deeper[deeper.len().min(2)..];
    pane(&mut c, t, f, Rect::new(body.x, body.y, half, body.h), here, &found, Some(2));
    c.fill_rect(body.x + half, body.y, gap, body.h, t.pal.track);
    pane(&mut c, t, f, Rect::new(body.x + half + gap, body.y, half, body.h), "Download/Skyward", inside, None);
    key_bar(
        &mut c,
        t,
        f,
        l,
        &[
            Key { icon: Icon::Backup, label: own("复制", "複製", "Copy") },
            Key { icon: Icon::UsbDrive, label: own("移动", "移動", "Move") },
            Key { icon: Icon::Wipe, label: own("删除", "刪除", "Delete") },
            Key { icon: Icon::Log, label: own("改名", "改名", "Rename") },
            Key { icon: Icon::More, label: own("更多", "更多", "More") },
        ],
        &mut out,
    );
    Frame { back: false, header: false, ..Frame::new(t, c, out, l.pick(FILES_TWIN), top) }
}

/// Candidate b, a file manager as Material Files lays one out: one
/// breadcrumb, a file to a row in two lines, a hairline between rows.
pub fn files_list(cx: &Ctx) -> Frame {
    let (t, f, l) = (cx.t, cx.f, cx.state.lang);
    let m = &t.m;
    let mut c = sheet(cx);
    let mut out = Vec::new();
    let top = head_top(m);
    let head = m.dp(46.0);
    back(&mut c, t, top, head, &mut out);
    let crumbs = ["sdcard", "Download"];
    let mut x = m.margin + m.dp(42.0);
    for (k, crumb) in crumbs.iter().enumerate() {
        if k > 0 {
            chevron_right(&mut c, t, x + m.dp(5.0), top + head / 2.0, m.dp(4.5), t.pal.chevron);
            x += m.dp(16.0);
        }
        let w = c.text_width(&f.heading, crumb, m.dp(14.0));
        c.text_vc(&f.heading, crumb, x, top + head / 2.0, m.dp(14.0), t.pal.text, None);
        x += w + m.dp(4.0);
    }
    for (k, icon) in [Icon::Layers, Icon::More].into_iter().enumerate() {
        icons::glyph(&mut c, icon, m.w as f32 - m.margin - m.dp(16.0) - m.dp(40.0) * (1.0 - k as f32), top + head / 2.0, m.dp(20.0), t.pal.text);
    }
    hairline(&mut c, top + head, 0.0, m.w as f32, t.pal.track);
    let found = items(cx, 9);
    let row_h = m.dp(56.0);
    let mut y = top + head;
    for item in &found {
        if y + row_h > m.h as f32 - m.dp(84.0) {
            break;
        }
        icons::glyph(&mut c, if item.folder { Icon::Folder } else { Icon::Log }, m.margin + m.dp(20.0), y + row_h / 2.0, m.dp(22.0), if item.folder { t.pal.accent } else { t.pal.subtitle });
        let tx = m.margin + m.dp(46.0);
        let (tt, tb) = f.heading.ink(m.dp(15.0));
        let ink = y + row_h / 2.0 - m.dp(11.0) - (tt + tb) / 2.0;
        c.text_top(&f.heading, &item.name, tx, ink, m.dp(15.0), t.pal.text, Some(m.w as f32 - tx - m.margin - m.dp(8.0)));
        c.text_top(&f.body, &item.detail, tx, ink + m.dp(21.0), m.dp(11.5), t.pal.subtitle, None);
        y += row_h;
        hairline(&mut c, y - 1.0, m.margin + m.dp(46.0), m.w as f32 - m.margin, t.pal.track);
    }
    let pill = Rect::new(m.w as f32 / 2.0 - m.dp(64.0), m.h as f32 - m.dp(76.0), m.dp(128.0), m.dp(46.0));
    c.shadow_round_rect(pill.x, pill.y, pill.w, pill.h, pill.h / 2.0, m.dp(8.0), t.pal.shadow);
    c.fill_round_rect(pill.x, pill.y, pill.w, pill.h, pill.h / 2.0, t.pal.accent);
    icons::glyph(&mut c, Icon::Backup, pill.x + m.dp(26.0), pill.y + pill.h / 2.0, m.dp(18.0), Rgba::rgb(255, 255, 255));
    c.text_vc(&f.heading, l.pick(PASTE), pill.x + m.dp(44.0), pill.y + pill.h / 2.0, m.dp(14.0), Rgba::rgb(255, 255, 255), None);
    out.push(Hit { rect: pill, action: Action::Open(Screen::Toolbox) });
    Frame { back: false, header: false, ..Frame::new(t, c, out, l.pick(FILES_LIST), top) }
}

/// Candidate c, a file manager laid out as a gallery is: a path on top,
/// three columns of tiles below, five keys along the bottom.
pub fn files_grid(cx: &Ctx) -> Frame {
    let (t, f, l) = (cx.t, cx.f, cx.state.lang);
    let m = &t.m;
    let mut c = sheet(cx);
    let mut out = Vec::new();
    let top = head_top(m);
    let head = m.dp(46.0);
    back(&mut c, t, top, head, &mut out);
    let capsule = Rect::new(m.margin + m.dp(42.0), top + m.dp(7.0), m.w as f32 - m.margin * 2.0 - m.dp(42.0 + 38.0), m.dp(32.0));
    c.fill_round_rect(capsule.x, capsule.y, capsule.w, capsule.h, capsule.h / 2.0, t.pal.search);
    let path = cx.state.files.path.as_str();
    let path = if path.is_empty() { "/" } else { path };
    c.text_vc(&f.body, path, capsule.x + m.dp(14.0), capsule.y + capsule.h / 2.0, m.dp(12.5), t.pal.text, Some(capsule.w - m.dp(24.0)));
    icons::glyph(&mut c, Icon::Layers, m.w as f32 - m.margin - m.dp(14.0), top + head / 2.0, m.dp(20.0), t.pal.text);
    let found = items(cx, 12);
    let gap = m.dp(10.0);
    let cols = 3;
    let cell = (m.w as f32 - m.margin * 2.0 - gap * (cols - 1) as f32) / cols as f32;
    let tall = m.dp(104.0);
    let grid_top = top + head + m.dp(2.0);
    for (k, item) in found.iter().enumerate() {
        let (col, row) = (k % cols, k / cols);
        let r = Rect::new(m.margin + (cell + gap) * col as f32, grid_top + (tall + gap) * row as f32, cell, tall);
        if r.y + r.h > m.h as f32 - m.dp(60.0) {
            break;
        }
        c.fill_round_rect(r.x, r.y, r.w, r.h, m.dp(14.0), t.pal.card);
        icons::glyph(&mut c, if item.folder { Icon::Folder } else { Icon::Log }, r.x + r.w / 2.0, r.y + m.dp(38.0), m.dp(30.0), if item.folder { t.pal.accent } else { t.pal.subtitle });
        let name = clip(&c, &f.body, &item.name, m.dp(11.5), r.w - m.dp(14.0));
        c.text_center(&f.body, &name, r.x + r.w / 2.0, r.y + m.dp(78.0), m.dp(11.5), t.pal.text);
    }
    key_bar(
        &mut c,
        t,
        f,
        l,
        &[
            Key { icon: Icon::Backup, label: own("复制", "複製", "Copy") },
            Key { icon: Icon::UsbDrive, label: own("移动", "移動", "Move") },
            Key { icon: Icon::Wipe, label: own("删除", "刪除", "Delete") },
            Key { icon: Icon::Log, label: own("改名", "改名", "Rename") },
            Key { icon: Icon::More, label: own("更多", "更多", "More") },
        ],
        &mut out,
    );
    Frame { back: false, header: false, ..Frame::new(t, c, out, l.pick(FILES_GRID), top) }
}
