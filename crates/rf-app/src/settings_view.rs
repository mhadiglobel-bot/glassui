Warning: truncated output (original token count: 95522)
Total output lines: 7886

//! Settings page (Location::Settings), laid out like Files: a navigation column on the left,
//! one page of cards on the right. Every card is one setting: icon, title, optional
//! description, and its control (a switch, a drop-down that opens our Acrylic menu, buttons) —
//! or an expander with child settings.

use std::collections::HashSet;
use std::path::PathBuf;

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use gpui_platform_windows::hybrid;

use crate::fluent_menu::{self, Item, Menu, MenuIcon};
use crate::select_box::{Choice, select_box};
use crate::i18n::Lang;
use crate::settings::{
    self, AnimPref, BackdropPref, ClickPref, DatePref, DefaultView, DeletePref, DialogPlacement, FolderAnimPref, IconThemePref, IdePref, PlaceholderIconsPref,
    ProgramCommands, RendererPref, Settings, StartupPref, ThemePref,
};
use crate::settings_nav::{self as nav, Cat, Place, Sub};
use crate::t;
use crate::look::config::LookSettings;
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Appearance,
    Dock,
    Desktop,
    Layout,
    Files,
    FileTypes,
    Actions,
    Tags,
    Look,
    Ferry,
    Search,
    Addons,
    Advanced,
    Speed,
    Organizer,
    About,
}

const PAGES: [(Page, L, &str); 17] = [
    (Page::General, L::Settings, "Genel"),
    (Page::Appearance, L::Palette, "Görünüm"),
    (Page::Dock, L::PanelBottom, "Dock"),
    (Page::Desktop, L::Monitor, "Masaüstü"),
    (Page::Layout, L::LayoutGrid, "Sayfa düzeni"),
    (Page::Files, L::Folder, "Dosyalar ve klasörler"),
    (Page::FileTypes, L::FileType, "Dosya türleri"),
    (Page::Actions, L::Keyboard, "Eylemler"),
    (Page::Tags, L::Tag, "Etiketler"),
    (Page::Look, L::Eye, "DirectLook"),
    (Page::Search, L::Search, "HyperSearch"),
    (Page::Ferry, L::Send, "Ferry"),
    (Page::Addons, L::Package, "Eklenti mağazası"),
    (Page::Advanced, L::Wrench, "Gelişmiş"),
    (Page::Speed, L::Gauge, "Hız testi"),
    (Page::Organizer, L::WandSparkles, "Dosya düzenleyici"),
    (Page::About, L::Info, "Hakkında"),
];

/// The pages that are experimental: marked with a small "Deneysel" pill in the page list and "(deneysel)" in their title. The mark is
/// NOT part of the page name in [`PAGES`], so the search and the translations still know the pages as "Dock" and "Masaüstü".
fn experimental(page: Page) -> bool {
    // (the Dock and the desktop are no longer experimental since 1.0.7)
    matches!(page, Page::Ferry)
}

/// The heading of a page: its name, and "(deneysel)" after it for an experimental page.
fn page_title(page: Page, name: &str) -> String {
    if experimental(page) { format!("{name} ({})", t!("deneysel")) } else { name.to_string() }
}

/// The quiet pill next to an experimental page's name in the page list (the same for every such page).
pub(crate) fn experimental_pill(p: &Palette) -> Div {
    div().flex_shrink_0().whitespace_nowrap().px(px(6.)).py(px(1.)).rounded_full().border_1().border_color(p.border).text_size(px(10.)).text_color(p.text_secondary).child(t!("Deneysel"))
}

/// Which page is shown and which expanders are open (kept while the app runs).
struct Ui {
    /// Where Settings stands: a category, and a sub-page in it or its list of cards (`settings_nav`).
    at: Place,
    /// The search box's text at the last paint (Back needs to know whether the results are on screen).
    query_now: String,
    /// The query a search result was picked for: its page is shown with the query kept in the box (D1268); Back, or a change of
    /// the query, shows the results again.
    result_for: Option<String>,
    open: HashSet<&'static str>,
    /// The search box above the pages (made at the first draw: it needs a window).
    search: Option<Entity<gpui_kit::component::input::InputState>>,
    /// One focus handle per HyperGlass slider (made at the first draw, kept so the arrow keys have something to be focused on).
    hg_focus: Vec<FocusHandle>,
    /// How wide the Settings pane was at its last paint, logical px (0: not painted yet). The list of pages is drawn as a strip of
    /// icons when the pane is narrow ([`nav_is_strip`]).
    pane_w: f32,
}
impl Global for Ui {}

/// The pane's width under which the list of pages is a strip of icons, and the widths of the list in its two forms.
const NAV_STRIP_BELOW: f32 = 640.0;
const NAV_W: f32 = 232.0;
const NAV_STRIP_W: f32 = 60.0;

/// Whether the list of pages is drawn as a strip of icons: the pane is narrow, and the full list (232 px) would leave the settings
/// themselves a column too thin to read (the user's pictures: the app's sidebar and this list took 464 px of a 736 px window, and the
/// settings had 200). A pane that has not been measured yet gets the full list.
pub(crate) fn nav_is_strip(pane_w: f32) -> bool {
    pane_w > 0.0 && pane_w < NAV_STRIP_BELOW
}

fn ui(cx: &mut App) -> &mut Ui {
    if !cx.has_global::<Ui>() {
        cx.set_global(Ui { at: Place::sub(Sub::GeneralLanguage), query_now: String::new(), result_for: None, open: HashSet::new(), search: None, hg_focus: Vec::new(), pane_w: 0.0 });
    }
    cx.global_mut::<Ui>()
}

/// How wide the settings of the page shown are (the pane without the list of pages), logical px; 0 before the first paint. The store
/// page chooses how many cards go in a row by it.
pub(crate) fn content_width(cx: &mut App) -> f32 {
    let w = ui(cx).pane_w;
    if w <= 0.0 { 0.0 } else { w - if nav_is_strip(w) { NAV_STRIP_W } else { NAV_W } - 44.0 }
}

/// A setting found while every page is built for the search: its texts and where it is.
#[derive(Debug, Clone, PartialEq)]
struct Found {
    title: String,
    desc: Option<String>,
    sub: Sub,
    /// The expander it is inside (opened when the result is picked).
    expander: Option<&'static str>,
}

thread_local! {
    /// Some while the pages are being built to list their settings (see [`collect`]).
    static COLLECT: std::cell::RefCell<Option<Vec<Found>>> = const { std::cell::RefCell::new(None) };
    static COLLECT_AT: std::cell::Cell<(Sub, Option<&'static str>)> = const { std::cell::Cell::new((Sub::GeneralLanguage, None)) };
}

thread_local! {
    /// The setting a search result was picked for (issue 126): its row is marked, and the page is scrolled to it once.
    static FIND: std::cell::RefCell<Option<FindTarget>> = const { std::cell::RefCell::new(None) };
    /// The settings page's scroll, for that one scroll (set by every [`render`]).
    static PAGE_SCROLL: std::cell::RefCell<Option<ScrollHandle>> = const { std::cell::RefCell::new(None) };
}

struct FindTarget {
    title: String,
    scrolled: bool,
}

thread_local! {
    /// The descriptions opened in full by a click (their settings' titles). Cleared when another page is opened: a page shows its
    /// long descriptions shortened again.
    static DESC_OPEN: std::cell::RefCell<HashSet<String>> = std::cell::RefCell::new(HashSet::new());
    /// Whether each long description fits whole in two lines at its last drawn width, per Settings view (two windows can show a
    /// page at two widths) and per title.
    static DESC_FITS: std::cell::RefCell<std::collections::HashMap<(Option<EntityId>, String), bool>> = std::cell::RefCell::new(std::collections::HashMap::new());
    /// The view whose Settings page is being built (set by every [`render`]), for the keys of `DESC_FITS`.
    static DESC_OWNER: std::cell::Cell<Option<EntityId>> = const { std::cell::Cell::new(None) };
}

/// A description this long or shorter is shown whole; a longer one is cut between `DESC_CUT_FROM` and here (the user, 2026-12-07:
/// "the descriptions should not take so much room", with a reasonable and somewhat flexible character limit rather than one line).
const DESC_FULL: usize = 160;
const DESC_CUT_FROM: usize = 120;
/// Less than this would be hidden: the whole text is shown (a click for a few words is not worth it).
const DESC_HIDDEN_MIN: usize = 40;

/// Where a long description is cut, as the length in bytes of the part shown (on a character boundary); `None`: shown whole. At the
/// last sentence end between the 120th and the 160th character, else at the last space there, else at the 160th character.
pub(crate) fn desc_cut(text: &str) -> Option<usize> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let total = chars.len();
    if total <= DESC_FULL {
        return None;
    }
    let sentence = (DESC_CUT_FROM - 1..DESC_FULL)
        .rev()
        .find(|&i| matches!(chars[i].1, '.' | '!' | '?') && chars.get(i + 1).is_some_and(|c| c.1.is_whitespace()))
        .map(|i| i + 1);
    let n = sentence.or_else(|| (DESC_CUT_FROM..=DESC_FULL).rev().find(|&i| chars[i].1.is_whitespace())).unwrap_or(DESC_FULL);
    if total - n < DESC_HIDDEN_MIN {
        return None;
    }
    Some(chars.get(n).map_or(text.len(), |c| c.0))
}

/// The shown part of a cut description: `…` after it when the cut is inside a sentence; none after a full stop (the "More" after it
/// says there is more).
fn desc_short(text: &str, at: usize) -> String {
    let part = text[..at].trim_end();
    if part.ends_with(['.', '!', '?']) { part.to_string() } else { format!("{part}…") }
}

/// The settings whose description is a warning that must stay whole (what the switch does to Windows' sign-in or asks the
/// administrator for).
fn never_cut(title: &str) -> bool {
    [t!("Yönetici izni gereken özellikler"), t!("Windows kabuğu olarak glassui (deneysel)")].contains(&title)
}

/// `text` written so that Markdown shows it as it is: every punctuation mark Markdown could read is escaped, and a line break stays
/// one. Pure.
fn md_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        match c {
            '\\' | '`' | '*' | '_' | '{' | '}' | '[' | ']' | '(' | ')' | '#' | '+' | '-' | '.' | '!' | '|' | '<' | '>' | '~' | '&' => {
                out.push('\\');
                out.push(c);
            }
            // (a backslash at the end of a line is Markdown's line break)
            '\n' => out.push_str("\\\n"),
            _ => out.push(c),
        }
    }
    out
}

/// A setting's description as text that can be selected and copied (the user, 2026-12-08: "buradaki adres kopyalanamıyor veya
/// seçilemiyor. hiç bir açıklama seçilemiyor": the add-on's folder path, written in its description, could not be copied).
fn selectable(id: String, text: &str) -> AnyElement {
    gpui_kit::component::text::TextView::markdown(SharedString::from(id), md_literal(text)).selectable(true).into_any_element()
}

/// A setting's description: whole when short or when it fits in two lines, else cut (`desc_cut`) with "More" after it, which opens
/// or closes the rest. A setting a search result was picked for shows its description whole.
fn desc_view(p: &Palette, title: &str, desc: SharedString) -> AnyElement {
    let text = div().text_xs().text_color(p.text_secondary);
    let Some(at) = desc_cut(&desc).filter(|_| !never_cut(title)) else {
        return text.child(selectable(format!("desc-text-{title}"), &desc)).into_any_element();
    };
    // Whether it fits is known only after layout: measured there, for the next frame.
    let fits_key = (DESC_OWNER.with(|o| o.get()), title.to_string());
    let measure_key = fits_key.clone();
    let measured = desc.clone();
    let probe = canvas(
        move |bounds, window, _| {
            let style = window.text_style();
            let size = style.font_size.to_pixels(window.rem_size());
            let lines = window
                .text_system()
                .shape_text(measured.clone(), size, &[style.to_run(measured.len())], Some(bounds.size.width), None)
                .map_or(usize::MAX, |lines| lines.iter().map(|l| l.wrap_boundaries().len() + 1).sum());
            let fits = lines <= 2;
            // A refresh asked for while the window draws is dropped, so it gets a frame of its own.
            if DESC_FITS.with(|f| f.borrow_mut().insert(measure_key.clone(), fits)) != Some(fits) {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();
    let found = FIND.with(|f| f.borrow().as_ref().is_some_and(|t| t.title == title));
    if found || DESC_FITS.with(|f| f.borrow().get(&fits_key).copied()).unwrap_or(false) {
        return text.relative().child(probe).child(selectable(format!("desc-text-{title}"), &desc)).into_any_element();
    }
    let open = DESC_OPEN.with(|o| o.borrow().contains(title));
    let shown = if open {
        format!("{} [{}](less)", md_literal(&desc), md_literal(t!("Daha az")))
    } else {
        format!("{} [{}](more)", md_literal(&desc_short(&desc, at)), md_literal(t!("Devamı")))
    };
    let key = title.to_string();
    let link_key = key.clone();
    let words = gpui_kit::component::text::TextView::markdown(SharedString::from(format!("desc-text-{title}")), shown)
        .selectable(true)
        .on_link_click(move |_, _, window, _| {
            desc_toggle(&link_key);
            window.refresh();
        });
    div()
        .id(SharedString::from(format!("desc-{title}")))
        .cursor_pointer()
        .on_click(move |ev, window, cx| {
            // The press started a text selection, which the window's selection layer ends on this same mouse-up; stopping the event
            // here kept it from getting there, so the selection went on following the pointer with no button held (issue 1518). It is
            // ended first.
            gpui_kit::base::TextSelection::end(window, cx);
            // (the row around it may have a click of its own, an expander's header: this one is the description's: review)
            cx.stop_propagation();
            // a drag or a double click selects words in it: that does not fold it
            if let ClickEvent::Mouse(m) = ev {
                let moved = m.up.position - m.down.position;
                if moved.x.abs() > px(3.) || moved.y.abs() > px(3.) || m.up.click_count > 1 {
                    return;
                }
            }
            desc_toggle(&key);
            window.refresh();
        })
        .child(text.relative().child(probe).child(words))
        .into_any_element()
}

/// Opens a shortened description whole, or shortens it again.
fn desc_toggle(title: &str) {
    DESC_OPEN.with(|o| {
        let mut o = o.borrow_mut();
        if !o.remove(title) {
            o.insert(title.to_string());
        }
    });
}

/// How long the picked setting's row stays marked.
const FIND_MARK_FOR: std::time::Duration = std::time::Duration::from_millis(1600);

/// A setting's row as drawn: when a search result was picked for it, with a soft accent wash, and the page scrolled (at its first paint)
/// so that the row stands near the top.
pub(crate) fn found_mark<E: Styled + ParentElement>(title: &str, p: &Palette, row: E) -> E {
    if collecting() || !FIND.with(|f| f.borrow().as_ref().is_some_and(|t| t.title == title)) {
        return row;
    }
    row.relative().rounded(theme::RADIUS).bg(p.accent.opacity(0.18)).child(
        canvas(
            |_, _, _| (),
            |bounds, _, window, _| {
                let first = FIND.with(|f| f.borrow_mut().as_mut().is_some_and(|t| !std::mem::replace(&mut t.scrolled, true)));
                if let (true, Some(scroll)) = (first, PAGE_SCROLL.with(|s| s.borrow().clone())) {
                    let (view, offset) = (scroll.bounds(), scroll.offset());
                    let y = offset.y - (bounds.top() - view.top() - px(24.));
                    scroll.set_offset(point(offset.x, y.min(px(0.))));
                    window.refresh();
                }
            },
        )
        .absolute()
        .size_full(),
    )
}

pub(crate) fn collecting() -> bool {
    COLLECT.with(|c| c.borrow().is_some())
}

/// Notes a setting's texts (the card and row builders call it; a no-op outside a search).
fn note_setting(title: &str, desc: Option<&str>) {
    COLLECT.with(|c| {
        if let Some(list) = c.borrow_mut().as_mut() {
            let (sub, expander) = COLLECT_AT.with(|a| a.get());
            list.push(Found { title: title.to_string(), desc: desc.map(str::to_string), sub, expander });
        }
    });
}

/// The words people use for a setting when they ask for it (on Discord and GitHub, December 2026) that its own title and description
/// do not hold: the search finds the setting by them too, in English and in Turkish. Keyed by the setting's title (its Turkish
/// source text, as drawn); a test checks that every title still exists.
const SEARCH_WORDS: &[(&str, &str)] = &[
    ("Arka plan malzemesi", "glass transparent see-through blur acrylic mica solid screenshot screen sharing cam şeffaf saydam bulanık ekran görüntüsü paylaşım"),
    ("Açılır menü malzemesi", "glass transparent blur right-click context menu cam şeffaf saydam sağ tık"),
    ("Düz arka plan", "glass transparent see-through blur opaque taskbar screenshot screen sharing cam şeffaf saydam bulanık görev çubuğu ekran görüntüsü"),
    ("Simge büyütme", "zoom magnify hover grow bigger animation icons taskbar yakınlaştır büyüt büyüme hover animasyon simge görev çubuğu"),
    ("Pencere büyütüldüğünde dock'u incelt", "zoom grow hover bigger smaller shrink taskbar animation maximized büyüme küçülme görev çubuğu animasyon"),
    ("Windows görev çubuğu tamamen gizli kalsın", "taskbar slides pops up auto-hide autohide windows taskbar shows görev çubuğu otomatik gizle çıkıyor beliriyor"),
    ("Dock'u otomatik gizle", "taskbar auto-hide autohide hide görev çubuğu otomatik gizle sakla"),
    ("Dock boyutu", "size bigger smaller icons tray scale boyut büyük küçük simge tepsi"),
    ("Sıkışık tepsi", "tray icons spacing system tray notification area tepsi simge aralık bildirim alanı"),
    ("Windows Görev Yöneticisi yerine HyperTask'ı aç", "task manager taskmgr ctrl shift esc görev yöneticisi"),
    ("Klasör boyutlarını hesapla", "folder size sizes size column klasör boyutu boyut sütunu"),
    ("Küçük resimleri göster", "thumbnails previews pictures images önizleme resim görsel"),
    ("Boşluk QuickLook'u açsın", "space spacebar preview quick look boşluk tuşu önizleme"),
    ("Sağ tık menüsünde her zaman tüm komutlar", "right-click context menu missing commands shift create shortcut sağ tık eksik komut kısayol oluştur"),
    ("Animasyonlar", "animation motion effects reduce animasyon hareket efekt"),
    ("Hızlı dosya işlemleri", "copy move speed slow stuck engine kopyala taşı hız yavaş takılıyor motor"),
    ("Başka yerden açılan klasörler", "new tab new window separate windows open folder tabs explorer win+e double click desktop yeni sekme yeni pencere ayrı pencere klasör aç sekmeler masaüstü"),
    ("Varsayılan dosya yöneticisi olarak ayarla", "default file explorer win+e replace explorer open folders varsayılan dosya gezgini explorer yerine"),
    ("Explorer'da açılan klasör pencereleri", "file explorer windows replace explorer catch dosya gezgini explorer yerine"),
    ("Windows kabuğu olarak glassui (deneysel)", "shell explorer.exe replace explorer desktop taskbar start menu kabuk masaüstü görev çubuğu başlat"),
    ("Pencere kapatılınca arka planda çalışmaya devam et", "background tray fast start win+e speed arka plan tepsi hızlı açılış"),
    ("Windows başladığında glassui'ı aç", "startup autostart boot sign in başlangıç otomatik başlat açılış"),
    ("Yeniden başlat ve kapat sormadan çalışsın", "shutdown power confirm confirmation restart yeniden başlat kapat onay"),
];

/// [`SEARCH_WORDS`] of a setting by its title as drawn, in whatever language is active ("" when it has none).
fn search_words(title: &str) -> &'static str {
    SEARCH_WORDS.iter().find(|(t, _)| *t == title || crate::i18n::t(t) == title).map_or("", |(_, w)| w)
}

/// The settings whose title, description or [`SEARCH_WORDS`] have every word of `query` (case-insensitive). The name and blurb of
/// the sub-page a setting lives on count too (issue 3448): "HyperMouse" and "hyper mouse" find that page's settings although
/// neither setting spells the page's name, and "Scrolling and mouse" finds the one setting on that page.
fn matching(all: Vec<Found>, query: &str) -> Vec<Found> {
    let words: Vec<String> = query.split_whitespace().map(rf_core::entry::fold_case).collect();
    let mut seen = HashSet::new();
    all.into_iter()
        .filter(|f| {
            // (the English name too, in any other language: issue 381, a setting known from an English issue or changelog)
            let desc = f.desc.as_deref().unwrap_or("");
            let info = nav::info(f.sub);
            let page = [info.name, info.shown_name(), crate::i18n::t(info.shown_name()), info.blurb, crate::i18n::t(info.blurb)];
            let english = [crate::i18n::english_of(&f.title), crate::i18n::english_of(desc), crate::i18n::english_of(info.name), crate::i18n::english_of(info.shown_name()), crate::i18n::english_of(info.blurb)];
            let text = rf_core::entry::fold_case(&format!("{} {} {} {} {}", f.title, desc, page.join(" "), english.iter().flatten().copied().collect::<Vec<_>>().join(" "), search_words(&f.title)));
            !words.is_empty() && words.iter().all(|w| text.contains(w.as_str()))
        })
        // (a setting drawn twice on a page is one result)
        .filter(|f| seen.insert((f.title.clone(), f.sub)))
        .collect()
}

/// Every setting of every page: the pages are built once with the builders noting their texts.
fn collect(p: &Palette, s: &Settings, cx: &mut App) -> Vec<Found> {
    COLLECT.with(|c| *c.borrow_mut() = Some(Vec::new()));
    // every old page once: its marks say which sub-page each row is noted under
    for (page, _, _) in PAGES {
        let _ = page_parts(page, p, s, cx);
    }
    COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default()
}

/// The old flat page a sub-page is the home of (`nav::from_old`'s other way): its experimental mark and Ferry's "seen" come from it.
fn old_page_of(sub: Sub) -> Option<Page> {
    PAGES.iter().map(|x| x.0).find(|&pg| nav::from_old(pg).sub == Some(sub))
}

thread_local! {
    /// The sub-page whose rows a page function is making now (`part_at`): a heading that only repeats its name is left out.
    static CURRENT_PART: std::cell::Cell<Option<Sub>> = const { std::cell::Cell::new(None) };
}

/// Whether a page's old heading only repeats the name of the sub-page it is on now ("Sağ tık menüsü" on Sağ tık menüsü, "SOL ADA" on
/// "Dock: sol ada"): one name is a part of the other, case aside.
fn heading_repeats(heading: &str, sub_name: &str) -> bool {
    let (h, n) = (rf_core::entry::fold_case(heading), rf_core::entry::fold_case(sub_name));
    !h.is_empty() && (n.contains(&h) || h.contains(&n))
}

thread_local! {
    /// The marks of the page being built (`part_at`): from this row of its list on, the rows are this sub-page's.
    static PARTS: std::cell::RefCell<Vec<(usize, Sub)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// From row `len` of a page function's list on, its rows are `sub`'s; the search notes the rows made from here on there too.
pub(crate) fn part_at(len: usize, sub: Sub) {
    PARTS.with(|x| x.borrow_mut().push((len, sub)));
    CURRENT_PART.with(|c| c.set(Some(sub)));
    note_as(sub);
}

/// The rows made from here on are noted by the search under `sub` (a row made before it is put into its page's list).
pub(crate) fn note_as(sub: Sub) {
    if collecting() {
        COLLECT_AT.with(|a| a.set((sub, None)));
    }
}

/// The old pages that give rows to sub-pages, and to which (in the order a sub-page shows rows from several pages). A page not in
/// the list gives all its rows to its own sub-page (`nav::from_old`).
const SOURCES: &[(Page, &[Sub])] = &[
    (Page::General, &[Sub::GeneralLanguage, Sub::GeneralStartup, Sub::Tabs, Sub::ContextMenu, Sub::TwinPane, Sub::Scrolling, Sub::HyperMouse, Sub::Shortcuts, Sub::GeneralSeasonal]),
    (Page::Files, &[Sub::FilesView, Sub::FilesBehaviour, Sub::FilesDelete, Sub::FilesArchives, Sub::FilesCopy, Sub::FileSearch, Sub::GeneralLanguage, Sub::FilesSizes, Sub::AppearanceSidebar, Sub::Aliases]),
    (Page::Appearance, &[Sub::AppearanceTheme, Sub::AppearanceWindow, Sub::Tabs, Sub::AppearanceBars, Sub::AppearanceSidebar, Sub::FilesView, Sub::FilesPreview, Sub::AppearanceHome]),
    (Page::Advanced, &[Sub::FilesArchives, Sub::GeneralBackup, Sub::GeneralStartup, Sub::GeneralOps, Sub::FilesCopy, Sub::FilesDelete, Sub::Performance, Sub::Integration, Sub::Admin, Sub::ContextMenu, Sub::Diagnostics, Sub::Developer]),
    (Page::Look, &[Sub::LookWindow, Sub::LookContent, Sub::LookTypes]),
    (Page::Dock, &[Sub::DockGeneral, Sub::DockLeft, Sub::DockMiddle, Sub::DockRight]),
];

/// The subs an old page gives rows to.
fn sources_of(page: Page) -> Vec<Sub> {
    SOURCES.iter().find(|x| x.0 == page).map_or_else(|| nav::from_old(page).sub.into_iter().collect(), |x| x.1.to_vec())
}

/// An old page's rows, cut at its marks into the parts of its sub-pages (in the page's order; a sub-page may have several parts).
fn page_parts(page: Page, p: &Palette, s: &Settings, cx: &mut App) -> Vec<(Sub, Vec<AnyElement>)> {
    let home = nav::from_old(page).sub.unwrap_or(Sub::GeneralLanguage);
    PARTS.with(|x| x.borrow_mut().clear());
    CURRENT_PART.with(|c| c.set(Some(home)));
    note_as(home);
    let rows = build_page(page, p, s, cx);
    CURRENT_PART.with(|c| c.set(None));
    let marks = PARTS.with(|x| std::mem::take(&mut *x.borrow_mut()));
    let mut parts: Vec<(Sub, Vec<AnyElement>)> = vec![(home, Vec::new())];
    let mut next = marks.into_iter().peekable();
    for (i, row) in rows.into_iter().enumerate() {
        while next.peek().is_some_and(|m| m.0 <= i) {
            let (_, sub) = next.next().unwrap();
            parts.push((sub, Vec::new()));
        }
        parts.last_mut().unwrap().1.push(row);
    }
    parts
}

/// A sub-page's settings: its parts of every old page that gives it rows.
fn build_sub(sub: Sub, p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    let mut out = Vec::new();
    for page in PAGES.iter().map(|x| x.0).filter(|&pg| sources_of(pg).contains(&sub)) {
        for (part, rows) in page_parts(page, p, s, cx) {
            if part == sub {
                out.extend(rows);
            }
        }
    }
    out
}

/// Whether a sub-page is experimental (marked in its title and on its card).
fn experimental_sub(sub: Sub) -> bool {
    old_page_of(sub).is_some_and(experimental)
}

fn build_page(page: Page, p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    match page {
        Page::General => general(p, s, cx),
        Page::Appearance => appearance(p, s, cx),
        Page::Dock => {
            let size = crate::dock::size_slider::control(p, s, cx);
            let side = crate::dock::side_card::card(p, s, cx);
            let opacity = crate::dock_page::opacity_slider(p, s, cx);
            // a part of the dock that could not start tells the page so (a look in the background; not while the search builds pages)
            if !collecting() {
                crate::dock::parts_status::poll(cx);
            }
            // (the weather-from-position card is part of the page, directly under the weather city's row: `dock_page::page`)
            crate::dock_page::page(p, s, Some(size), Some(side), Some(opacity))
        }
        Page::Desktop => crate::desktop_page::page(p, s),
        Page::Layout => layout(p, s, cx),
        Page::Files => files(p, s, cx),
        Page::FileTypes => crate::open_rules_page::page(p, s),
        Page::Actions => actions(p, s, cx),
        Page::Tags => tags(p, cx),
        Page::Look => look(p, s, cx),
        Page::Ferry => crate::ferry::page(p, s, cx),
        Page::Search => quick_search_cards(p, s, cx),
        Page::Addons => crate::addons_page::page(p, cx),
        // the developer tools are a part of Gelişmiş (they had a page of their own)
        Page::Advanced => {
            let mut v = advanced(p, s, cx);
            part_at(v.len(), Sub::Developer);
            v.push(section(p, t!("Geliştirici araçları")));
            v.extend(dev(p, s, cx));
            v
        }
        Page::Speed => crate::bench_view::page(p, cx),
        Page::Organizer => crate::organizer::page::page(p, cx),
        Page::About => about(p, cx),
    }
}

/// The message a second launch with `--settings=<page>` sends to the running copy: this, then the page's name.
pub const OPEN_PAGE_PREFIX: &str = "glassui-settings-page:";

/// The page `--settings=<name>` asks for (an unknown name: DirectLook's, what the argument was first made for).
pub fn page_from_arg(name: &str) -> Page {
    match name {
        "speed" => Page::Speed,
        "general" => Page::General,
        "appearance" => Page::Appearance,
        "dock" => Page::Dock,
        "filetypes" => Page::FileTypes,
        "hypersearch" => Page::Search,
        "advanced" => Page::Advanced,
        "addons" => Page::Addons,
        "about" => Page::About,
        _ => Page::Look,
    }
}

pub fn open_page(page: Page, cx: &mut App) {
    open_place(nav::from_old(page), cx);
}

/// Opens a place of Settings. A category with one sub-page opens that sub-page (it has no list of cards).
pub fn open_place(place: Place, cx: &mut App) {
    let subs = nav::subs(place.cat);
    let place = match place.sub {
        None if subs.len() == 1 => Place::sub(subs[0].sub),
        _ => place,
    };
    if ui(cx).at != place {
        DESC_OPEN.with(|o| o.borrow_mut().clear());
        // Each page starts at its top (issue 335: the page picked next stood where the last one had been scrolled to). A setting
        // picked from the search is scrolled to afterwards, at its first paint.
        PAGE_SCROLL.with(|s| {
            if let Some(scroll) = s.borrow().as_ref() {
                scroll.set_offset(Point::default());
            }
        });
    }
    ui(cx).at = place;
}

/// Whether Settings shows a page (else the search's results): no query, or a result picked for this very query.
fn shows_page(query: &str, result_for: Option<&str>) -> bool {
    query.is_empty() || result_for == Some(query)
}

/// What Back does in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackStep {
    /// From a page opened from the search back to its results.
    Results,
    /// One level up (a sub-page to its category's cards).
    To(Place),
    /// Out of Settings: the tab's own Back (the results themselves are on screen, or Settings is at its top).
    Leave,
}

fn back_step(query: &str, result_for: Option<&str>, at: Place) -> BackStep {
    if !query.is_empty() {
        // a picked result's page, or the results (going up a level behind them would be a Back nobody sees: review)
        return if result_for == Some(query) { BackStep::Results } else { BackStep::Leave };
    }
    nav::up(at).map_or(BackStep::Leave, BackStep::To)
}

/// The picked result's query, while it still stands: a box cleared since ends it (else typing the same word again showed the old
/// page instead of the results: review).
fn result_for_now(query: &str, result_for: Option<&str>) -> Option<String> {
    if query.is_empty() { None } else { result_for.map(str::to_string) }
}

/// From a page opened from the search back to the results of the query that is still in the box (the results from their top, not
/// where the page was scrolled to).
fn show_results(cx: &mut App) {
    ui(cx).result_for = None;
    PAGE_SCROLL.with(|s| {
        if let Some(scroll) = s.borrow().as_ref() {
            scroll.set_offset(Point::default());
        }
    });
}

/// Whether what happened in the search box asks for the results again: Enter, or the box being clicked into (typing does it already:
/// a changed query is no picked one).
fn shows_results_again(ev: &gpui_kit::component::input::InputEvent) -> bool {
    use gpui_kit::component::input::InputEvent;
    matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Focus)
}

/// Back in Settings (the tab's Back, Alt+Left, the mouse's back button): from a page opened from the search back to its results;
/// else one level up, from a sub-page to its category's cards. False when the tab's own Back is to go on.
pub fn go_up(cx: &mut App) -> bool {
    let step = { let u = ui(cx); back_step(&u.query_now, u.result_for.as_deref(), u.at) };
    if step == BackStep::Results {
        show_results(cx);
        return true;
    }
    match step {
        BackStep::To(place) => {
            open_place(place, cx);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- controls

/// A Windows 11 switch with its state word ("Açık"/"Kapalı") on the left. Over glass the track and the thumb are the liquid ones
/// (`liquid::switch_track`); the word and the click are the same.
pub(crate) fn switch(id: impl Into<ElementId>, p: &Palette, on: bool, toggle: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    let id: ElementId = id.into();
    let track: AnyElement = if p.liquid {
        crate::liquid::switch_track(id, p, on, false, toggle)
    } else {
        let knob = if on { p.accent_text } else { p.text_secondary };
        h_flex()
            .id(id)
            .w(px(40.))
            .h(px(20.))
            .px(px(3.))
            .items_center()
            .rounded_full()
            .border_1()
            // Tab reaches the switch, Enter / Space flips it
            .tab_index(0)
            .when(on, |d| d.bg(p.accent).border_color(p.accent).justify_end())
            .when(!on, |d| d.border_color(p.text_secondary).hover(|s| s.bg(p.hover)))
            .child(div().size(px(12.)).rounded_full().bg(knob))
            .on_click(move |_, window, cx| toggle(window, cx))
            .into_any_element()
    };
    h_flex()
        .gap_3()
        .items_center()
        .child(div().text_sm().text_color(p.text_secondary).child(if on { t!("Açık") } else { t!("Kapalı") }))
        .child(track)
        .into_any_element()
}

/// Switch bound to a boolean setting.
pub(crate) fn sw(id: &'static str, p: &Palette, on: bool, set: fn(&mut Settings, bool)) -> AnyElement {
    switch(id, p, on, move |_, cx| settings::update(cx, |s| set(s, !on)))
}

/// A button showing the current value; clicking opens the choices in our menu.
/// The size steps of the list's rows or of the grid's tiles, by their height in pixels (names like "Medium" read as other
/// things in some languages: "Orta" had become "Fair"); the default step is marked.
fn size_steps<const N: usize>(px: [f32; N], default: u8) -> Vec<(u8, String)> {
    (0..N as u8)
        .map(|i| {
            let mut label = format!("{} px", px[i as usize] as u32);
            if i == default {
                label = format!("{label} ({})", t!("varsayılan"));
            }
            (i, label)
        })
        .collect()
}

pub(crate) fn dropdown<T: Copy + PartialEq + 'static>(id: &'static str, p: &Palette, current: T, options: Vec<(T, String)>, set: fn(&mut Settings, T)) -> AnyElement {
    dropdown_with_disabled(id, p, current, options, |_| false, set)
}

pub(crate) fn dropdown_with_disabled<T: Copy + PartialEq + 'static>(
    id: &'static str,
    p: &Palette,
    current: T,
    options: Vec<(T, String)>,
    is_disabled: impl Fn(T) -> bool + Copy + 'static,
    set: fn(&mut Settings, T),
) -> AnyElement {
    let label = options.iter().find(|(v, _)| *v == current).map(|(_, l)| l.clone()).unwrap_or_default();
    select_box(id, p, label, move |_| {
        options
            .iter()
            .map(|(v, l)| {
                let v = *v;
                let disabled = is_disabled(v);
                Choice::new(l.clone(), v == current, move |_, cx| {
                    if !disabled {
                        settings::update(cx, |s| set(s, v));
                    }
                })
                .disabled(disabled)
            })
            .collect()
    })
}

/// Picks a freedesktop pack from `%APPDATA%\glassui\icon-themes`. Picking one switches the icon theme to it; "None" goes back
/// to the system pictures. The pack list is read when the menu opens, so a newly installed pack shows without a restart.
fn icon_pack_dropdown(p: &Palette) -> AnyElement {
    let current = settings::icon_theme_pack();
    let label: SharedString = if current.is_empty() {
        t!("Yerel (varsayılan)").into()
    } else {
        current.clone().into()
    };
    select_box("icon-theme-pack", p, label, move |_| {
        crate::icon_theme::refresh_packs();
        let none_label: SharedString = t!("Yerel (varsayılan)").into();
        let mut out = vec![Choice::new(none_label, current.is_empty(), |_, cx| {
            settings::update(cx, |s| {
                s.icon_theme = IconThemePref::Windows;
                s.icon_theme_pack.clear();
            });
        })];
        for name in crate::icon_theme::available_packs() {
            let selected = name == current;
            let pack = name.clone();
            out.push(Choice::new(name, selected, move |_, cx| {
                settings::update(cx, |s| {
                    s.icon_theme = IconThemePref::Freedesktop;
                    s.icon_theme_pack = pack.clone();
                });
            }));
        }
        out
    })
}

/// Helper to open the themes folder using the OpenIconThemesFolder action.
fn open_icon_themes_folder(window: &mut Window, cx: &mut App) {
    if let Some(d) = settings::app_dir() {
        let d = d.join("icon-themes");
        let _ = std::fs::create_dir_all(&d);
        window.dispatch_action(Box::new(crate::actions::OpenIconThemesFolder), cx);
    }
}

/// Variant picker for theme families such as Papirus / Papirus-Dark. Hidden when the selected
/// pack has no installed siblings. The pack name itself is the stored variant.
fn icon_variant_dropdown(p: &Palette) -> Option<AnyElement> {
    let current = settings::icon_theme_pack();
    let variants = crate::icon_theme::theme_variants(&current);
    if variants.len() < 2 {
        return None;
    }
    let selected_label: SharedString = variants
        .iter()
        .find(|(_, pack)| pack == &current)
        .map(|(label, _)| label.clone())
        .unwrap_or_else(|| current.clone())
        .into();
    let label: SharedString = format!("{}: {}", t!("Varyasyon"), selected_label).into();
    Some(select_box("icon-theme-variant", p, label, move |_| {
        crate::icon_theme::refresh_packs();
        variants
            .iter()
            .map(|(label, pack)| {
                let selected = pack == &current;
                let pack = pack.clone();
                let label: SharedString = label.clone().into();
                Choice::new(label, selected, move |_, cx| {
                    settings::update(cx, |s| {
                        s.icon_theme = IconThemePref::Freedesktop;
                        s.icon_theme_pack = pack.clone();
                    });
                })
            })
            .collect()
    }))
}

pub(crate) fn button(id: impl Into<ElementId>, p: &Palette, label: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .id(id)
        .h(px(32.))
        .px_4()
        .flex()
        .items_center()
        .rounded(theme::RADIUS_SM)
        .bg(p.hover)
        .border_1()
        .border_color(p.border)
        .text_sm()
        .cursor_pointer()
        // Tab reaches the button, Enter / Space presses it
        .tab_index(0)
        .hover(|s| s.bg(p.pressed))
        .active(|s| s.opacity(0.8))
        .child(label.into())
        .on_click(move |_, window, cx| run(window, cx))
        .into_any_element()
}

fn icon_button(id: impl Into<ElementId>, p: &Palette, icon: L, tip: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    let tip: SharedString = tip.into();
    let dark = p.dark;
    let base = div()
        .id(id)
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tab_index(0)
        .active(|s| s.opacity(0.8));
    let styled = if p.liquid {
        base.rounded_full()
            .bg(crate::liquid::dropdown_fill(dark, false))
            .hover(move |s| s.bg(crate::liquid::dropdown_fill(dark, true)))
    } else {
        base.rounded(theme::RADIUS_SM)
            .bg(p.hover)
            .border_1()
            .border_color(p.border)
            .hover(|s| s.bg(p.pressed))
    };
    styled
        .tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
        .child(Icon::new(icon).size(px(16.)).text_color(p.text_secondary))
        .on_click(move |_, window, cx| run(window, cx))
        .into_any_element()
}

// ---------------------------------------------------------------- layout pieces

/// The narrowest a setting's words (its title and the line under it) are drawn, logical px.
///
/// WHY (the General page in a narrow window looked broken). A setting's row was: picture, words, control, side by side, and the words were what gave way: the
/// control kept its width (a list is never narrower than 180 px), so in a narrow window the words were pressed into a column one
/// letter wide and a title stood letter under letter. Now the words never go under this width. When the row has no room for the words
/// and the control side by side, the CONTROL goes to a line of its own under them ([`beside`]), as a form does on a narrow page.
pub(crate) const WORDS_MIN: f32 = 120.0;

/// A setting's control, placed after its words: it keeps its own width, stays at the right end, and wraps to a line of its own when
/// the row is too narrow for both (the row is a wrapping one). It is never wider than the row.
pub(crate) fn beside(control: AnyElement) -> Div {
    h_flex().flex_shrink_0().max_w_full().ml_auto().child(control)
}

pub(crate) fn card_body(p: &Palette, icon: L, title: SharedString, desc: Option<SharedString>, control: Option<AnyElement>) -> Div {
    card_body_marked(p, icon, title, false, desc, control)
}

/// [`card_body`], with the "Experimental" pill after the title when `experimental` (an add-on that says so in `addons.json`).
pub(crate) fn card_body_marked(p: &Palette, icon: L, title: SharedString, experimental: bool, desc: Option<SharedString>, control: Option<AnyElement>) -> Div {
    note_setting(&title, desc.as_deref());
    let marked = title.clone();
    let row = h_flex()
        .min_h(px(64.))
        .px_4()
        .py_3()
        .gap_x_4()
        .gap_y_2()
        .items_center()
        .flex_wrap()
        .child(
            // (the picture and the words stay together: it is the control that wraps)
            h_flex()
                .flex_1()
                .min_w(px(WORDS_MIN + 34.))
                .gap_4()
                .items_center()
                .child(Icon::new(icon).size(px(18.)).flex_shrink_0().text_color(p.text))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().text_sm().child(title.clone()))
                                .when(experimental, |r| r.child(experimental_pill(p))),
                        )
                        .children(desc.map(|d| desc_view(p, &title, d))),
                ),
        )
        .children(control.map(beside));
    found_mark(&marked, p, row)
}

pub(crate) fn shell(p: &Palette) -> Div {
    v_flex().w_full().rounded(theme::RADIUS).bg(p.hover).border_1().border_color(p.border)
}

/// One setting row.
pub(crate) fn card(p: &Palette, icon: L, title: &str, desc: Option<&str>, control: AnyElement) -> AnyElement {
    shell(p)
        .child(card_body(p, icon, title.to_string().into(), desc.map(|d| d.to_string().into()), Some(control)))
        .into_any_element()
}

/// A disk kind's name, as Settings shows it.
fn disk_kind_name(kind: rf_win::drives::DiskKind) -> &'static str {
    use rf_win::drives::DiskKind::*;
    match kind {
        Hdd => t!("Sabit disk (HDD)"),
        SataSsd => t!("SATA SSD"),
        NvmeSsd => t!("NVMe SSD"),
        DramlessSsd => t!("DRAM'siz NVMe SSD"),
        UsbStick => t!("USB bellek, hafıza kartı"),
        Network => t!("Ağ"),
        Unknown => t!("Bilinmiyor"),
    }
}

/// What to say when the kind chosen by hand is not the one Windows reports: what the choice costs.
fn disk_kind_warning(detected: rf_win::drives::DiskKind, chosen: rf_win::drives::DiskKind) -> Option<&'static str> {
    use rf_win::drives::DiskKind::*;
    if detected == chosen || detected == Unknown {
        return None;
    }
    Some(match (detected, chosen) {
        (Hdd, _) => t!("Windows bunu dönen bir disk olarak bildiriyor: aynı anda birden çok dosya kopyalamak kafayı dosyalar arasında gezdirir ve kopyaları çok yavaşlatabilir."),
        (DramlessSsd, NvmeSsd) => t!("Windows bunu DRAM'siz bir SSD olarak bildiriyor: büyük kopyalarda diskin önbelleği dolunca hız düşebilir."),
        (_, Hdd) => t!("Windows bunu dönen bir disk olarak bildirmiyor: dosyalar tek tek kopyalanır, kopyalar gereğinden yavaş olur."),
        _ => t!("Windows bu sürücüyü başka bir tür olarak bildiriyor; kopyalama hızı seçtiğiniz türe göre ayarlanır."),
    })
}

/// The drives the copy engine sizes its work for, each with what Windows reports (read once a minute at most: a query per drive is
/// a few device calls, not something to do on every frame).
fn detected_disks() -> Vec<(String, String, rf_win::drives::DiskKind)> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static SEEN: Mutex<Option<(Instant, Vec<(String, String, rf_win::drives::DiskKind)>)>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, list)) = seen.as_ref()
        && when.elapsed() < Duration::from_secs(60)
    {
        return list.clone();
    }
    let list: Vec<(String, String, rf_win::drives::DiskKind)> = rf_win::drives::list_drives()
        .into_iter()
        .filter(|d| matches!(d.kind, rf_win::drives::DriveKind::Fixed | rf_win::drives::DriveKind::Removable))
        .map(|d| {
            let info = rf_win::drives::disk_info(&d.root);
            let name = info.model.clone().unwrap_or_else(|| d.label.clone());
            (format!("{}:", d.letter.to_ascii_uppercase()), name, rf_win::drives::kind_from(&info))
        })
        .collect();
    *seen = Some((Instant::now(), list.clone()));
    list
}

/// Settings › Advanced › Disk kinds for copying: each drive, what Windows reports, and the kind the copy engine uses (Automatic, or
/// one chosen by hand, with a warning when it is not what Windows reports).
fn disk_kinds(p: &Palette, s: &Settings, cx: &mut App) -> AnyElement {
    let chosen = s.copy_disk_kinds.clone();
    let pp = *p;
    expander(
        "disk-kinds",
        p,
        L::HardDrive,
        t!("Kopyalamada disk türleri"),
        Some(t!("Kopyalama motoru her sürücüde aynı anda kaç dosya kopyalayacağını diskin türüne göre seçer: dönen diskte tek tek, SSD'de birçoğunu birden. Otomatik, Windows'un bildirdiğini kullanır.")),
        None,
        move || {
            detected_disks()
                .into_iter()
                .map(|(drive, model, detected)| {
                    let current = chosen.get(&drive).copied();
                    let label: SharedString = match current {
                        None => format!("{} ({})", t!("Otomatik"), disk_kind_name(detected)).into(),
                        Some(k) => disk_kind_name(k).into(),
                    };
                    let key = drive.clone();
                    let picker = select_box(SharedString::from(format!("disk-kind-{drive}")), &pp, label, move |_| {
                        let mut out = vec![{
                            let key = key.clone();
                            Choice::new(format!("{} ({})", t!("Otomatik"), disk_kind_name(detected)), current.is_none(), move |_, cx| {
                                let key = key.clone();
                                settings::update(cx, move |s| {
                                    s.copy_disk_kinds.remove(&key);
                                })
                            })
                        }];
                        for kind in rf_win::drives::DiskKind::CHOICES {
                            let key = key.clone();
                            out.push(Choice::new(disk_kind_name(kind).to_string(), current == Some(kind), move |_, cx| {
                                let key = key.clone();
                                settings::update(cx, move |s| {
                                    s.copy_disk_kinds.insert(key, kind);
                                })
                            }));
                        }
                        out
                    });
                    let mut desc = format!("{model} · {}: {}", t!("Windows'un bildirdiği"), disk_kind_name(detected));
                    if let Some(w) = current.and_then(|c| disk_kind_warning(detected, c)) {
                        desc = format!("{desc}\n⚠ {w}");
                    }
                    card(&pp, L::HardDrive, &drive, Some(&desc), picker)
                })
                .collect()
        },
        cx,
    )
}

/// A card that opens to show `children` (state kept per `key`).
fn expander(key: &'static str, p: &Palette, icon: L, title: &str, desc: Option<&str>, control: Option<AnyElement>, children: impl FnOnce() -> Vec<AnyElement>, cx: &mut App) -> AnyElement {
    let open = ui(cx).open.contains(key);
    let chevron = div()
        .id(SharedString::from(format!("exp-chev-{key}")))
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::RADIUS_SM)
        .child(Icon::new(if open { L::ChevronUp } else { L::ChevronDown }).size(px(14.)));
    // The whole header opens and closes the card, as Windows 11's own Settings do (issue 392: only the small arrow did). A control
    // in the header (a switch, a list) keeps its press to itself, or using it would also open or close the card.
    let control = control.map(|c| div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(c));
    let header_control = h_flex().gap_2().items_center().children(control).child(chevron).into_any_element();
    let body = div()
        .id(SharedString::from(format!("exp-head-{key}")))
        .rounded(theme::RADIUS)
        .cursor_pointer()
        .hover(|s| s.bg(p.pressed))
        .on_click(move |_, window, cx| {
            let u = ui(cx);
            if !u.open.remove(key) {
                u.open.insert(key);
            }
            window.refresh();
        })
        .child(card_body(p, icon, title.to_string().into(), desc.map(|d| d.to_string().into()), Some(header_control)));
    // (a search looks inside closed expanders too)
    let kids = if open || collecting() {
        let at = COLLECT_AT.with(|a| a.get());
        COLLECT_AT.with(|a| a.set((at.0, Some(key))));
        let kids = children();
        COLLECT_AT.with(|a| a.set(at));
        Some(kids)
    } else {
        None
    };
    shell(p).child(body).when_some(kids.filter(|_| open), |d, kids| d.child(div().h(px(1.)).bg(p.divider)).child(v_flex().py_1().children(kids))).into_any_element()
}

/// A child row inside an expander (…69522 tokens truncated…log_reg::is_enabled(classes);
                if programs.is_empty() && !dialogs_on {
                    if !crate::settings_transfer::apply_import(text, dialogs, true, cx) {
                        notice_on(origin, t!("Ayarları içe aktar"), t!("Ayarlar alınamadı. Ayrıntı günlükte.").into(), cx);
                    }
                    return;
                }
                let mut what: Vec<String> = programs.iter().map(|k| program_key_name(k).to_string()).collect();
                // (Ferry's three switches are one line)
                what.dedup();
                if dialogs_on {
                    what.push(t!("glassui'ın Aç / Kaydet pencereleri").to_string());
                }
                let message = format!("{}\n\n• {}", t!("Bu dosya glassui'ın çalıştıracağı programları da değiştiriyor. Yalnızca dosyaya güveniyorsan al:"), what.join("\n• "));
                // The question goes to the window the click came from first (issue 2635): after the file dialog closes there
                // may be no active window, and the import then ended here without asking or saying anything.
                let mut asked = None;
                for w in [Some(origin), cx.active_window(), cx.windows().first().copied()].into_iter().flatten() {
                    let message = message.clone();
                    match w.update(cx, |_, window, cx| {
                        crate::prompt::pick_rich(
                            t!("Ayarları içe aktar"),
                            message,
                            None,
                            vec![
                                (t!("Bunları da al").into(), crate::prompt::Kind::Normal),
                                (t!("Benimkiler kalsın").into(), crate::prompt::Kind::Primary),
                                (t!("İptal").into(), crate::prompt::Kind::Normal),
                            ],
                            window,
                            cx,
                        )
                    }) {
                        Ok(rx) => {
                            asked = Some(rx);
                            break;
                        }
                        Err(e) => log::warn!("import settings: the question could not be shown on a window: {e}"),
                    }
                }
                let Some(rx) = asked else {
                    log::warn!("import settings: no window could show the question so nothing was imported");
                    return;
                };
                cx.spawn(async move |cx| {
                    let take = match rx.await {
                        Ok(0) => true,
                        Ok(1) => false,
                        _ => return,
                    };
                    cx.update(|cx| {
                        if !crate::settings_transfer::apply_import(text, dialogs, take, cx) {
                            notice_on(origin, t!("Ayarları içe aktar"), t!("Ayarlar alınamadı. Ayrıntı günlükte.").into(), cx);
                        }
                    });
                })
                .detach();
            }
        });
    })
    .detach();
}

/// What the import question calls a key of [`crate::settings_transfer::PROGRAM_KEYS`].
fn program_key_name(key: &str) -> &'static str {
    match key {
        "git_path" => t!("Git programı"),
        "ide_path" => t!("Kod düzenleyici"),
        "terminal_path" => t!("Terminal"),
        "quicklook_path" => t!("QuickLook program yolu"),
        "text_editor_path" => t!("Metin düzenleyici"),
        "open_rules" => t!("Dosya türlerinin açıldığı programlar"),
        "toolbar_commands" => t!("Özel komutlar"),
        "app_icon" => t!("Uygulama simgesi"),
        "background_image" => t!("Arka plan resmi"),
        "dock_start_icon" => t!("Başlat düğmesi simgesi"),
        "ferry_enabled" | "ferry_visibility" | "ferry_auto_accept_trusted" => t!("Ferry"),
        _ => t!("Tema klasörü"),
    }
}

/// The drives to pick from for the drives-to-index card (issue 736), read off the UI thread like
/// the editors are: a network drive whose server is away answers slowly. With them, the letters
/// the automatic set would index with and without hard drives, so the card can draw every drive
/// with its switch already right. Refreshed while the page is open: a drive plugged in
/// meanwhile shows up.
type DrivePick = (Vec<rf_win::drives::Drive>, Vec<String>, Vec<String>, Vec<rf_win::syncroots::SyncRoot>);

fn drive_pick(cx: &mut App) -> DrivePick {
    static PICK: parking_lot::Mutex<Option<(std::time::Instant, DrivePick)>> = parking_lot::Mutex::new(None);
    static LOOKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let fresh = PICK.lock().as_ref().is_some_and(|(at, _)| at.elapsed() < std::time::Duration::from_secs(60));
    if !fresh && !LOOKING.swap(true, std::sync::atomic::Ordering::Relaxed) {
        cx.spawn(async move |cx| {
            let pick = cx
                .background_executor()
                .spawn(async {
                    let drives = rf_win::drives::list_drives();
                    let letters = |roots: Vec<std::path::PathBuf>| {
                        roots.iter().filter_map(|r| r.to_string_lossy().chars().next().map(|c| c.to_ascii_uppercase().to_string())).collect::<Vec<_>>()
                    };
                    (drives, letters(rf_win::indexer::local_roots(false)), letters(rf_win::indexer::local_roots(true)), rf_win::syncroots::list())
                })
                .await;
            *PICK.lock() = Some((std::time::Instant::now(), pick));
            LOOKING.store(false, std::sync::atomic::Ordering::Relaxed);
            let _ = cx.update(|cx| cx.refresh_windows());
        })
        .detach();
    }
    PICK.lock().as_ref().map(|(_, d)| d.clone()).unwrap_or_else(|| (Vec::new(), Vec::new(), Vec::new(), Vec::new()))
}

/// The drives of the name index, one switch each (issue 736). Toggling one freezes the automatic
/// set into the list of drives to index, so a drive that appears later is not indexed unasked —
/// and a network drive (SMB share) only ever is when it was picked here.
fn index_drives_card(p: &Palette, s: &Settings, cx: &mut App) -> AnyElement {
    let (drives, auto_soft, auto_hard, clouds) = drive_pick(cx);
    let auto: HashSet<String> = if s.index_hard_drives { auto_hard } else { auto_soft }.into_iter().collect();
    let mut rows = v_flex().py_1();
    // (an empty slot of a card reader is no drive to index: Windows lists it, and it has nothing in it)
    for d in drives.into_iter().filter(|d| !d.no_media) {
        let letter = d.letter.to_ascii_uppercase().to_string();
        let on = s.index_drives.iter().any(|l| l.eq_ignore_ascii_case(&letter)) || (s.index_drives.is_empty() && auto.contains(&letter));
        let (auto_at_click, letter_at_click) = (auto.iter().cloned().collect::<Vec<String>>(), letter.clone());
        rows = rows.child(
            h_flex()
                .min_h(px(40.))
                .pl(px(56.))
                .pr_4()
                .gap_3()
                .items_center()
                .child(Icon::new(if d.kind == rf_win::drives::DriveKind::Network { L::Network } else { L::HardDrive }).size(px(14.)).text_color(p.text_secondary))
                .child(div().flex_1().min_w_0().text_sm().text_ellipsis().overflow_hidden().whitespace_nowrap().child(crate::places::drive_name(&d)))
                .child(switch(
                    ElementId::Name(SharedString::from(format!("idx-drive-{letter}"))),
                    p,
                    on,
                    move |_, cx| {
                        let (auto_at_click, letter) = (auto_at_click.clone(), letter_at_click.clone());
                        settings::update(cx, |s| {
                            let mut list: Vec<String> = if s.index_drives.is_empty() { auto_at_click } else { s.index_drives.clone() };
                            if list.iter().any(|l| l.eq_ignore_ascii_case(&letter)) {
                                list.retain(|l| !l.eq_ignore_ascii_case(&letter));
                            } else {
                                list.push(letter);
                                list.sort_by_key(|l| l.to_ascii_uppercase());
                            }
                            s.index_drives = list;
                        });
                    },
                )),
        );
    }
    // the cloud sync folders (OneDrive, Proton Drive, …): their directories are reparse points
    // the walk now enters, so a folder not picked here is left out of its drive's walk like an
    // excluded folder — the switch holds either way (issue 885)
    if !clouds.is_empty() {
        rows = rows
            .child(div().h(px(1.)).bg(p.divider))
            .child(
                h_flex()
                    .min_h(px(36.))
                    .pl(px(56.))
                    .pr_4()
                    .gap_2()
                    .items_center()
                    .child(Icon::new(L::Cloud).size(px(14.)).text_color(p.text_secondary))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().child(t!("Bulut klasörleri")))
                            .child(div().text_xs().text_color(p.text_secondary).child(t!("OneDrive ve benzeri bulut klasörleri buradan seçilir: seçilen klasörün kendi dizini tutulur, seçilmeyen disk taranırken atlanır."))),
                    ),
            );
        for r in clouds {
            let path = r.path.to_string_lossy().trim_end_matches('\\').to_string();
            let on = s.index_clouds.iter().any(|c| c.eq_ignore_ascii_case(&path));
            let picked = path.clone();
            rows = rows.child(
                h_flex()
                    .min_h(px(40.))
                    .pl(px(56.))
                    .pr_4()
                    .gap_3()
                    .items_center()
                    .child(Icon::new(L::Cloud).size(px(14.)).text_color(p.text_secondary))
                    .child(div().flex_1().min_w_0().text_sm().text_ellipsis().overflow_hidden().whitespace_nowrap().child(if r.name.is_empty() { path.clone() } else { r.name }))
                    .child(switch(
                        ElementId::Name(SharedString::from(format!("idx-cloud-{path}"))),
                        p,
                        on,
                        move |_, cx| {
                            let picked = picked.clone();
                            settings::update(cx, |s| {
                                if s.index_clouds.iter().any(|c| c.eq_ignore_ascii_case(&picked)) {
                                    s.index_clouds.retain(|c| !c.eq_ignore_ascii_case(&picked));
                                } else {
                                    s.index_clouds.push(picked);
                                }
                            });
                        },
                    )),
            );
        }
    }
    // the list stands under the card's words, not in the place of its control: a control keeps its own width, and the long line of
    // the cloud folders made the list wider than the card, with the switches cut off at its right end
    shell(p)
        .child(card_body(p, L::Network, t!("Dizine alınacak sürücüler").into(), Some(t!("Ağ sürücüleri (SMB paylaşımları) buradan seçilirse dizine alınır: değişiklikler izlenir ve dizin arada bir yeniden taranır. Bulut klasörleri (OneDrive ve benzeri) de buradan seçilir. Hiçbir sürücü seçilmemişse yerel diskler otomatik dizine alınır.")).map(Into::into), None))
        .child(rows)
        .into_any_element()
}

/// "Local drives' file names are kept in an index … · C:\ 2.1 million entries, 84 MB · E:\ indexing…"
fn name_index_status() -> String {
    let mut s = t!("Yerel sürücülerdeki dosya adları bir dizinde tutulur: alt klasörlerde arama milisaniyeler sürer. Dizin arka planda hazırlanır ve güncel tutulur.").to_string();
    let entries: std::collections::HashMap<PathBuf, usize> = rf_win::indexer::entries_so_far().into_iter().collect();
    let parts: Vec<String> = rf_win::indexer::status()
        .into_iter()
        .map(|(root, state, live, mem)| {
            let r = root.to_string_lossy().trim_end_matches('\\').to_string();
            match state {
                // how far the running build has got (issue 736: a drive that is building says so)
                rf_win::indexer::State::Building => {
                    let n = entries.get(&root).copied().unwrap_or(0);
                    format!("{r} {} ({} {})", t!("hazırlanıyor…"), crate::bench_view::count(n as u64), t!("öğe"))
                }
                rf_win::indexer::State::Failed => format!("{r} {}", t!("dizinlenemedi")),
                rf_win::indexer::State::Ready => {
                    t!("{root} {n} öğe, {mb} MB").replace("{root}", &r).replace("{n}", &crate::bench_view::count(live as u64)).replace("{mb}", &(mem >> 20).to_string())
                }
            }
        })
        .collect();
    if !parts.is_empty() {
        s.push_str(" · ");
        s.push_str(&parts.join(" · "));
    }
    s
}

/// The folders left out of the search index: the user's (removable) and the built-in ones.
fn index_exclusions(p: &Palette, s: &Settings) -> AnyElement {
    let mut list = v_flex().py_1();
    for (i, dir) in s.index_excluded.iter().enumerate() {
        let d = dir.clone();
        list = list.child(
            h_flex()
                .min_h(px(40.))
                .pl(px(56.))
                .pr_4()
                .gap_3()
                .items_center()
                .child(Icon::new(L::FolderX).size(px(14.)).text_color(p.text_secondary))
                .child(div().flex_1().min_w_0().text_sm().text_ellipsis().overflow_hidden().whitespace_nowrap().child(dir.clone()))
                .child(
                    div()
                        .id(("idx-excl-rm", i))
                        .p_1()
                        .rounded(theme::RADIUS_SM)
                        .hover(|st| st.bg(p.pressed))
                        .child(Icon::new(L::X).size(px(14.)).text_color(p.text_secondary))
                        .on_click(move |_, _, cx| {
                            let d = d.clone();
                            settings::update(cx, |s| s.index_excluded.retain(|e| *e != d));
                        }),
                ),
        );
    }
    let defaults = rf_win::nameindex::default_excluded_names().join(", ");
    shell(p)
        .child(
            h_flex()
                .min_h(px(48.))
                .pl(px(56.))
                .pr_4()
                .py_2()
                .gap_4()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().child(t!("Dizine alınmayan klasörler")))
                        .child(div().text_xs().text_color(p.text_secondary).child(format!(
                            "{} {defaults}, Windows. {}",
                            t!("Her zaman:"),
                            t!("Bu klasörlerin içinde arama diskte yapılır. Bir klasörü sağ tıklayıp \"Aramada dizine alma\" ile de ekleyebilirsiniz.")
                        ))),
                )
                .child(button("idx-excl-add", p, t!("Klasör ekle…"), |_, cx| {
                    // The dialog runs on the shell thread, never inside this click: its modal loop pumped the window's messages
                    // while the click still held the app, and the next one crashed it (issue 188: "click the Add Folders... Button
                    // ... crashes the App").
                    let (tx, rx) = futures::channel::oneshot::channel::<Option<std::path::PathBuf>>();
                    let title = t!("Dizine alınmayacak klasör").to_string();
                    rf_win::sta::run(move |owner| {
                        let _ = tx.send(rf_win::dialogs::pick(owner, &title, rf_win::dialogs::Pick::Folder));
                    });
                    cx.spawn(async move |cx| {
                        let Ok(Some(dir)) = rx.await else { return };
                        let d = dir.to_string_lossy().trim_end_matches('\\').to_string();
                        cx.update(|cx| {
                            settings::update(cx, |s| {
                                if !s.index_excluded.iter().any(|e| e.eq_ignore_ascii_case(&d)) {
                                    s.index_excluded.push(d);
                                }
                            });
                        });
                    })
                    .detach();
                })),
        )
        .when(!s.index_excluded.is_empty(), |d| d.child(div().h(px(1.)).bg(p.divider)).child(list))
        .into_any_element()
}

#[cfg(test)]
mod search_tests {
    use super::{COLLECT, COLLECT_AT, Found, matching};
    use crate::settings_nav::{Cat, Sub};
    use crate::settings::Settings;
    use crate::theme::Palette;

    #[test]
    fn settings_are_found_by_every_word_of_the_query() {
        let f = |title: &str, desc: Option<&str>, sub: Sub| Found { title: title.into(), desc: desc.map(str::to_string), sub, expander: None };
        let all = vec![
            f("Arşivleri klasör gibi aç", Some("ZIP, 7z ve tar dosyaları"), Sub::FilesArchives),
            f("Önizleme paneli", None, Sub::FilesPreview),
            f("Önizleme paneli", None, Sub::FilesPreview),
            f("İlerleme çubuğu", None, Sub::AppearanceTheme),
        ];
        let titles = |q: &str| matching(all.clone(), q).into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!(titles("arşiv"), vec!["Arşivleri klasör gibi aç"]);
        // a word of the description; every word must be there
        assert_eq!(titles("zip klasör"), vec!["Arşivleri klasör gibi aç"]);
        assert!(titles("zip panel").is_empty());
        // the same setting drawn twice is one result; the Turkish İ folds
        assert_eq!(titles("ÖNİZLEME"), vec!["Önizleme paneli"]);
        assert_eq!(titles("ilerleme"), vec!["İlerleme çubuğu"]);
        assert!(titles("   ").is_empty());
    }

    /// The words people ask with find the setting they mean, and every setting the list names still exists under that title.
    #[test]
    fn settings_are_found_by_the_words_people_ask_with() {
        for (title, _) in super::SEARCH_WORDS {
            assert!(crate::i18n_en::EN.iter().any(|(tr, _)| tr == title), "no setting is called {title:?} any more");
        }
        let f = |title: &str| Found { title: title.into(), desc: None, sub: Sub::AppearanceTheme, expander: None };
        let all = vec![f("Düz arka plan"), f("Simge büyütme"), f("Klasör boyutlarını hesapla"), f("Önizleme paneli")];
        let titles = |q: &str| matching(all.clone(), q).into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!(titles("transparent"), vec!["Düz arka plan"]);
        assert_eq!(titles("zoom"), vec!["Simge büyütme"]);
        assert_eq!(titles("folder size"), vec!["Klasör boyutlarını hesapla"]);
        assert_eq!(titles("şeffaf"), vec!["Düz arka plan"]);
    }

    /// Issue 3448: a setting is found by the name of the sub-page it lives on, although its own title and description never
    /// spell that name ("HyperMouse" found nothing), and by the page's blurb words too.
    #[test]
    fn settings_are_found_by_the_name_of_their_page() {
        let f = |title: &str, sub: Sub| Found { title: title.into(), desc: None, sub, expander: None };
        let all = vec![f("İmleç hareket bulanıklığı", Sub::HyperMouse), f("Sallayınca imleci büyüt", Sub::HyperMouse), f("Akıcı kaydırma", Sub::Scrolling), f("Kısayollar", Sub::Shortcuts)];
        let titles = |q: &str| matching(all.clone(), q).into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!(titles("HyperMouse"), vec!["İmleç hareket bulanıklığı", "Sallayınca imleci büyüt"]);
        assert_eq!(titles("hyper mouse"), vec!["İmleç hareket bulanıklığı", "Sallayınca imleci büyüt"]);
        // the blurb of the page counts: its words find the page's settings
        assert!(titles("sallayınca büyüyen").contains(&"İmleç hareket bulanıklığı".to_string()));
        // "Scrolling and mouse" is the page's English name: the one setting on it is found by it and by "fare" in Turkish
        assert_eq!(titles("kaydırma ve fare"), vec!["Akıcı kaydırma"]);
        assert!(titles("mouse").contains(&"Akıcı kaydırma".to_string()));
        // a page name does not pull in settings from other pages
        assert!(!titles("HyperMouse").contains(&"Kısayollar".to_string()));
    }

    /// Pull request 1103: "Klasöre taşı" is a new row of the item menu, so its switch is off by default, and the search finds it by
    /// its name (the row is the menu's own label, translated already), and by its English name in another language (issue 381).
    #[test]
    fn the_move_to_a_folder_switch_is_off_by_default_and_found_by_its_name() {
        assert!(!Settings::default().menu.move_to);
        let both: &[&str] = &["klasöre taşı", "move to a folder", "move"];
        for (lang, queries) in [(crate::i18n::Lang::Tr, both), (crate::i18n::Lang::En, &both[1..])] {
            crate::i18n::set(lang);
            let entry = Found { title: crate::t!("Klasöre taşı").into(), desc: None, sub: Sub::ContextMenu, expander: Some("ctx") };
            for &q in queries {
                assert_eq!(matching(vec![entry.clone()], q).len(), 1, "query {q:?} missed in {lang:?}");
            }
        }
        crate::i18n::set(crate::i18n::Lang::Tr);
    }

    #[test]
    fn sidebar_rail_setting_is_searchable_by_rail_and_sidebar() {
        for lang in [crate::i18n::Lang::Tr, crate::i18n::Lang::En] {
            crate::i18n::set(lang);
            let entry = Found {
                title: crate::t!("Kenar çubuğu simge şeridi").into(),
                desc: Some(crate::t!("Açıkken kenar çubuğu dar bir simge şeridine dönüşür ve üstüne gelince açılır. Kenarını sürükleyerek de değiştirebilirsiniz.").into()),
                sub: Sub::AppearanceSidebar,
                expander: None,
            };
            for q in ["rail", "sidebar", "icon rail"] {
                assert_eq!(matching(vec![entry.clone()], q).len(), 1, "query {q:?} missed in {lang:?}");
            }
        }
        crate::i18n::set(crate::i18n::Lang::Tr);
    }

    /// Builds the Dock page the way the search does (the builders note their texts) and returns what was noted.
    fn noted_on_the_dock_page(s: &Settings, p: &Palette) -> Vec<Found> {
        COLLECT.with(|c| *c.borrow_mut() = Some(Vec::new()));
        COLLECT_AT.with(|a| a.set((Sub::DockGeneral, None)));
        let _ = crate::dock_page::page(p, s, None, None, None);
        COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default()
    }

    #[test]
    fn the_weather_from_position_card_stands_directly_after_the_weather_city_row() {
        crate::dock_page::while_turkish(|| {
            let p = Palette::light();
            let s = Settings { dock_enabled: true, ..Default::default() };
            let titles: Vec<String> = noted_on_the_dock_page(&s, &p).into_iter().map(|f| f.title).collect();
            let city = titles.iter().position(|t| t == "Hava durumu şehri").expect("the city row");
            assert_eq!(titles.get(city + 1).map(String::as_str), Some("Konumumu kullan"), "{titles:?}");
            // and it is in the left island's section, not after the last one: the next row after it is the middle island's first
            assert!(city + 2 < titles.len(), "the page goes on after the card: {titles:?}");
            assert_eq!(titles.iter().filter(|t| *t == "Konumumu kullan").count(), 1);
        });
    }

    /// Issue 2186: the shortcut editor's rows are made by hand, not by the card builders, so the search index never held
    /// them. Every command is found by its name and by its keys, and opens the keyboard page.
    #[test]
    fn the_shortcut_editor_commands_are_found_by_their_name_and_keys() {
        crate::i18n::set(crate::i18n::Lang::Tr);
        COLLECT.with(|c| *c.borrow_mut() = Some(Vec::new()));
        COLLECT_AT.with(|a| a.set((Sub::Shortcuts, None)));
        let _ = super::shortcut_grid(&Palette::light(), crate::command_palette::shortcut_entries(), None, &|_: &str| None);
        let all = COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default();
        let titles = |q: &str| matching(all.clone(), q).into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert!(titles("kopyala").iter().any(|t| t == "Kopyala"), "a command by its name: {:?}", titles("kopyala"));
        assert!(titles("ctrl+c").iter().any(|t| t == "Kopyala"), "a command by its keys: {:?}", titles("ctrl+c"));
        assert!(all.iter().all(|f| f.sub == Sub::Shortcuts), "every row is on the keyboard page");
    }

    #[test]
    fn the_dock_page_follows_the_look_page_and_the_search_finds_every_dock_setting_on_it() {
        crate::dock_page::while_turkish(|| {
            assert_eq!(crate::settings_nav::cat_of(Sub::DockGeneral), Cat::Shell, "the Dock is in Dock and shell");
            for p in [Palette::light(), Palette::dark()] {
                // dock off (the dimmed rows) and on (the live ones): the same texts are noted either way
                for dock_enabled in [false, true] {
                    let s = Settings { dock_enabled, ..Default::default() };
                    let noted = noted_on_the_dock_page(&s, &p);
                    let entries = crate::dock_page::entries();
                    // (the weather-from-position card stands right after the weather city's row, inside the page, and notes its texts too)
                    // (and the card of the right island's own buttons, at the end of the right island's section: one more)
                    // (and the card of what our control centre shows, right under that switch: one more)
                    let extra = crate::dock::weather_card::cards(&p, &s).len() + 2;
                    assert_eq!(noted.len(), entries.len() + extra, "one card per entry, none dropped and none twice");
                    assert_eq!(noted.last().map(|f| f.title.as_str()), Some("Durum simgeleri"), "the buttons' card closes the page");
                    for e in &entries {
                        // searched by its own title, and by a word of its description, it is found and opens the Dock page
                        let hits = matching(noted.clone(), e.title);
                        // (on its island's own sub-page: the Dock's settings are split by island)
                        assert!(hits.iter().any(|f| f.title == e.title && f.sub == e.section.sub()), "{} is not found by its title on its island's page", e.field);
                        if let Some(d) = e.desc {
                            let word = d.split_whitespace().find(|w| w.chars().count() > 6).unwrap_or(d);
                            assert!(matching(noted.clone(), word).iter().any(|f| f.title == e.title), "{} is not found by `{word}`", e.field);
                        }
                    }
                    assert!(noted.iter().all(|f| matches!(f.sub, Sub::DockGeneral | Sub::DockLeft | Sub::DockMiddle | Sub::DockRight)));
                }
            }
        });
    }
}

#[cfg(test)]
mod desktop_page_tests {
    use super::{COLLECT, COLLECT_AT, Found, PAGES, Page, experimental, matching, page_title};
    use crate::settings_nav::{Cat, Sub};
    use crate::settings::Settings;
    use crate::theme::Palette;

    fn noted_on_the_desktop_page(s: &Settings, p: &Palette) -> Vec<Found> {
        COLLECT.with(|c| *c.borrow_mut() = Some(Vec::new()));
        COLLECT_AT.with(|a| a.set((Sub::Desktop, None)));
        let _ = crate::desktop_page::page(p, s);
        COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default()
    }

    #[test]
    fn the_desktop_page_follows_the_dock_page_and_the_search_finds_every_desktop_setting_on_it() {
        crate::dock_page::while_turkish(|| {
            assert_eq!(crate::settings_nav::cat_of(Sub::Desktop), Cat::Shell, "the desktop is in Dock and shell, beside the Dock");
            for p in [Palette::light(), Palette::dark()] {
                for dock_enabled in [false, true] {
                    let s = Settings { dock_enabled, ..Default::default() };
                    let noted = noted_on_the_desktop_page(&s, &p);
                    let entries = crate::desktop_page::entries();
                    assert_eq!(noted.len(), entries.len(), "one card per entry, none dropped and none twice");
                    for e in &entries {
                        let hits = matching(noted.clone(), e.title);
                        assert!(hits.iter().any(|f| f.title == e.title && f.sub == Sub::Desktop), "{} is not found by its title", e.field);
                    }
                }
            }
        });
    }

    #[test]
    fn the_experimental_pages_are_marked_and_the_mark_is_not_part_of_their_names() {
        crate::dock_page::while_turkish(|| {
            let exp: Vec<Page> = PAGES.iter().map(|x| x.0).filter(|p| experimental(*p)).collect();
            assert_eq!(exp, [Page::Ferry], "exactly these (the Dock and the desktop are no longer experimental)");
            for (page, _, name) in PAGES {
                let title = page_title(page, name);
                if experimental(page) {
                    assert!(title.starts_with(name) && title.ends_with("(deneysel)"), "{title}");
                    assert!(!name.contains("eney"), "the name in the list stays plain so the search and the translation find it: {name}");
                } else {
                    assert_eq!(title, name, "a page that is not experimental is not marked");
                }
            }
            // the mark and the title word have their English pair
            let en: std::collections::HashSet<&str> = crate::i18n_en::EN.iter().map(|(k, _)| *k).collect();
            assert!(en.contains("Deneysel") && en.contains("deneysel"));
            assert!(en.contains("Masaüstü"));
        });
    }

    /// The text of the function that starts with `signature`, from its opening brace to the matching closing one (string literals are
    /// skipped, so a brace inside a text does not count). The page's own braces end it, not a marker comment that may be moved.
    fn fn_body<'a>(src: &'a str, signature: &str) -> &'a str {
        let start = src.find(signature).unwrap_or_else(|| panic!("{signature} is not in the file any more"));
        let open = start + src[start..].find('{').expect("a body");
        let (mut depth, mut in_str, mut esc) = (0usize, false, false);
        for (i, c) in src[open..].char_indices() {
            if in_str {
                match (esc, c) {
                    (true, _) => esc = false,
                    (false, '\\') => esc = true,
                    (false, '"') => in_str = false,
                    _ => {}
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[open..open + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("{signature} has no closing brace");
    }

    #[test]
    fn the_body_finder_stops_at_the_functions_own_closing_brace() {
        let src = "fn a() { let s = \"}{\"; if x { y } }
fn b() { z }";
        assert_eq!(fn_body(src, "fn a("), "{ let s = \"}{\"; if x { y } }");
        assert_eq!(fn_body(src, "fn b("), "{ z }");
    }

    #[test]
    fn nothing_of_the_dock_or_the_desktop_is_on_the_developer_or_advanced_page() {
        // the pages' builders live in this file: their source must not read or write a dock_*, shell_* (but shell_submenu) or desktop_* field
        let src = include_str!("settings_view.rs");
        let dev = fn_body(src, "fn dev(p: &Palette");
        let adv = fn_body(src, "fn advanced(p: &Palette");
        // (a finder that found the wrong text would let anything through: both pages are long and are made of rows)
        assert!(dev.len() > 300 && adv.len() > 300, "{} {}", dev.len(), adv.len());
        for (name, body) in [("dev", dev), ("advanced", adv)] {
            for needle in [".dock_", ".shell_desktop", ".shell_win", ".shell_own", ".shell_tray", ".shell_hide", ".desktop_"] {
                assert!(!body.contains(needle), "{name} page still touches {needle}");
            }
        }
    }
}

#[cfg(test)]
mod hyperglass_tests {
    use super::{Hg, SLIDER_W, THUMB, slider_key, slider_value_at};
    use crate::settings::Settings;

    /// The list of pages gives way before the settings do: in a narrow pane it is a strip of icons, and the settings' column is
    /// then wide enough for a setting's words and its widest control side by side or one under the other.
    #[test]
    fn only_a_drives_root_has_a_drive_letter() {
        use std::path::Path;
        assert_eq!(super::drive_letter(Path::new(r"V:\")), Some('V'));
        assert_eq!(super::drive_letter(Path::new("c:")), Some('C'));
        assert_eq!(super::drive_letter(Path::new("D:/")), Some('D'));
        for other in [r"C:\Users", r"\\server\share", "", "C", r"1:\", r"C:\\"] {
            assert_eq!(super::drive_letter(Path::new(other)), None, "{other:?}");
        }
    }

    #[test]
    fn hiding_and_showing_a_drive_keeps_the_letters_once_and_in_order() {
        let mut s = crate::settings::Settings::default();
        super::set_drive_hidden(&mut s, 'v', true);
        super::set_drive_hidden(&mut s, 'D', true);
        super::set_drive_hidden(&mut s, 'V', true);
        assert_eq!(s.hidden_drives, ["D", "V"]);
        super::set_drive_hidden(&mut s, 'd', false);
        assert_eq!(s.hidden_drives, ["V"]);
        super::set_drive_hidden(&mut s, 'Z', false);
        super::set_drive_hidden(&mut s, '1', true);
        assert_eq!(s.hidden_drives, ["V"], "a drive that was not hidden, and what is no drive, change nothing");
        // a list written by hand is cleaned the first time it is changed
        s.hidden_drives = vec!["v:".into(), "x".into(), "V".into(), "?".into()];
        super::set_drive_hidden(&mut s, 'A', true);
        assert_eq!(s.hidden_drives, ["A", "V", "X"]);
    }

    #[test]
    fn a_colour_of_the_users_own_is_kept_as_rrggbb_or_refused_with_words() {
        assert_eq!(super::accent_answer("f7630c"), Ok("#F7630C".to_string()));
        assert_eq!(super::accent_answer(" #abc "), Ok("#AABBCC".to_string()));
        assert!(super::accent_answer("turuncu").is_err());
        assert!(super::accent_answer("").is_err());
        // every colour that is offered is a colour, and none is offered twice
        let unique: std::collections::HashSet<u32> = super::ACCENT_CHOICES.into_iter().collect();
        assert_eq!(unique.len(), super::ACCENT_CHOICES.len());
        assert!(super::ACCENT_CHOICES.iter().all(|c| *c <= 0xFF_FFFF));
    }

    #[test]
    fn a_narrow_pane_gets_the_strip_of_icons_and_a_readable_column() {
        assert!(!super::nav_is_strip(0.0), "a pane that was not measured yet gets the full list");
        assert!(super::nav_is_strip(480.0), "the narrowest window with the app's sidebar open");
        assert!(super::nav_is_strip(super::NAV_STRIP_BELOW - 1.0));
        assert!(!super::nav_is_strip(super::NAV_STRIP_BELOW));
        assert!(!super::nav_is_strip(1200.0));
        // the settings' column with the strip, in the narrowest pane the app's window allows (480): room for a list of the widest
        // kind (320) on a line of its own inside a card's padding, and for the words at their narrowest
        let column = 480.0 - super::NAV_STRIP_W - 48.0;
        assert!(column - 32.0 >= 320.0, "{column}");
        assert!(column - 32.0 >= super::WORDS_MIN + 34.0);
        // and with the full list just above the limit the column is no narrower than that
        assert!(super::NAV_STRIP_BELOW - super::NAV_W - 48.0 >= column - 16.0);
    }

    #[test]
    fn the_thumbs_travel_maps_to_0_through_100() {
        // a slider at x = 100: the thumb's centre runs from 100 + 9 to 100 + 220 - 9 (the classic round thumb), or from + 11 (the liquid one)
        for thumb in [THUMB, crate::liquid::SL_REST_W] {
            let at = |x: f32| slider_value_at(x, 100.0, SLIDER_W, thumb);
            assert_eq!(at(100.0), 0, "left of the track");
            assert_eq!(at(100.0 + thumb / 2.0), 0);
            assert_eq!(at(100.0 + SLIDER_W - thumb / 2.0), 100);
            assert_eq!(at(100.0 + SLIDER_W + 500.0), 100, "far right of the track, as a drag goes on past the end");
            assert_eq!(at(-300.0), 0);
            let mid = at(100.0 + SLIDER_W / 2.0);
            assert_eq!(mid, 50, "the middle of the track is the middle of the range");
            // the thumb drawn for a value is under the pointer that gave it
            for v in [0u8, 1, 37, 52, 99, 100] {
                let centre = 100.0 + f32::from(v) / 100.0 * (SLIDER_W - thumb) + thumb / 2.0;
                assert_eq!(at(centre), v);
            }
        }
        // the liquid thumb's drawn centre (liquid::slider_centre) is the pointer position that gives the value; it grows about its
        // centre while it is held, so the mapping always uses the resting width
        for v in 0..=100u8 {
            let centre = 100.0 + crate::liquid::slider_centre(SLIDER_W, f32::from(v) / 100.0);
            assert_eq!(slider_value_at(centre, 100.0, SLIDER_W, crate::liquid::SL_REST_W), v);
        }
        // a box too small to hold the thumb does not divide by zero
        assert_eq!(slider_value_at(5.0, 0.0, 0.0, THUMB), 0);
    }

    #[test]
    fn keys_move_a_slider_by_one_ten_or_to_an_end() {
        assert_eq!(slider_key(50, "right", false), Some(51));
        assert_eq!(slider_key(50, "up", false), Some(51));
        assert_eq!(slider_key(50, "left", false), Some(49));
        assert_eq!(slider_key(50, "down", false), Some(49));
        assert_eq!(slider_key(50, "right", true), Some(60));
        assert_eq!(slider_key(50, "left", true), Some(40));
        assert_eq!(slider_key(50, "pageup", false), Some(60));
        assert_eq!(slider_key(50, "pagedown", false), Some(40));
        assert_eq!(slider_key(50, "home", false), Some(0));
        assert_eq!(slider_key(50, "end", false), Some(100));
        // at the ends they stay (and are still taken, so the file list does not move)
        assert_eq!(slider_key(0, "left", false), Some(0));
        assert_eq!(slider_key(3, "left", true), Some(0));
        assert_eq!(slider_key(100, "right", false), Some(100));
        assert_eq!(slider_key(95, "pageup", false), Some(100));
        // a value the file had out of range counts as 100
        assert_eq!(slider_key(200, "left", false), Some(99));
        // other keys are not the slider's
        assert_eq!(slider_key(50, "a", false), None);
        assert_eq!(slider_key(50, "enter", false), None);
        assert_eq!(slider_key(50, "tab", false), None);
    }

    #[test]
    fn each_slider_reads_and_writes_its_own_setting() {
        let mut s = Settings::default();
        for (i, which) in Hg::ALL.into_iter().enumerate() {
            which.set(&mut s, 10 + i as u8);
        }
        assert_eq!([s.hg_frost, s.hg_tint, s.hg_refraction, s.hg_saturation, s.hg_surface], [10, 11, 12, 13, 14]);
        for (i, which) in Hg::ALL.into_iter().enumerate() {
            assert_eq!(which.get(&s), 10 + i as u8);
            assert_eq!(which as usize, i, "the slider id is the position on the card");
        }
        // a number out of range is cut on both sides
        Hg::Frost.set(&mut s, 250);
        assert_eq!(s.hg_frost, 100);
        s.hg_tint = 180;
        assert_eq!(Hg::Tint.get(&s), 100);
    }

    #[test]
    fn every_label_and_description_is_there() {
        for which in Hg::ALL {
            assert!(!which.title().is_empty() && !which.desc().is_empty());
        }
    }
}

#[cfg(test)]
mod font_tests {
    use super::sort_font_names;

    #[test]
    fn font_names_are_filtered_deduped_and_alphabetical() {
        let names = vec![
            "Tahoma".into(),
            ".SystemUIFont".into(),
            "@Yu Gothic".into(),
            "   ".into(),
            "".into(),
            "arial".into(),
            "Arial".into(),
            "Arial".into(),
            "BIZ UDGothic".into(),
            "游ゴシック".into(),
            "Consolas".into(),
            " @Vertical".into(),
        ];
        assert_eq!(
            sort_font_names(names),
            vec!["Arial", "arial", "BIZ UDGothic", "Consolas", "Tahoma", "游ゴシック"]
        );
    }
}

#[cfg(test)]
mod desc_cut_tests {
    use super::desc_cut;

    /// The visible part of a cut description, in characters.
    fn shown(text: &str) -> Option<usize> {
        desc_cut(text).map(|bytes| {
            assert!(text.is_char_boundary(bytes), "cut inside a character");
            text[..bytes].chars().count()
        })
    }

    #[test]
    fn a_long_description_is_cut_at_a_sentence_and_a_short_one_is_kept() {
        // up to 160 characters: the whole text
        assert_eq!(shown(&"x".repeat(160)), None);
        // longer, but what would be hidden is under 40 characters: the whole text too
        assert_eq!(shown(&"x".repeat(199)), None);
        // a sentence ends at the 130th character: the cut is right after its full stop
        let sentence = format!("{}. {}", "a".repeat(129), "b".repeat(169));
        assert_eq!(sentence.chars().count(), 300);
        assert_eq!(shown(&sentence), Some(130));
        // no sentence end between 120 and 160: at the last space in that range (before it)
        let words = "abcd ".repeat(60);
        assert_eq!(shown(&words), Some(159));
        // Turkish letters are more than one byte: the cut stays on a character boundary, in the range
        let turkish = "ğüşıöç ".repeat(45);
        let n = shown(&turkish).expect("315 characters are cut");
        assert!((120..=160).contains(&n), "{n}");
    }

    #[test]
    fn a_cut_after_a_full_stop_gets_no_ellipsis_and_one_inside_a_sentence_does() {
        assert_eq!(super::desc_short("One sentence. Two", 13), "One sentence.");
        assert_eq!(super::desc_short("one two three", 7), "one two…");
    }
}

#[cfg(test)]
mod placement_tests {
    /// The sub-page a setting's row lands on, read from its page function's source: the last `part_at(…, Sub::X)` before its title
    /// (`None`: before any mark, the page's own sub-page).
    fn sub_in_source(func: &str, title: &str) -> Option<String> {
        let src = include_str!("settings_view.rs");
        let start = src.find(&format!("\nfn {func}(")).unwrap_or_else(|| panic!("fn {func} is not in the file"));
        let end = src[start + 1..].find("\nfn ").map_or(src.len(), |e| start + 1 + e);
        let body = &src[start..end];
        let at = body.find(&format!("t!(\"{title}\")")).unwrap_or_else(|| panic!("{title} is not in fn {func}"));
        let before = &body[..at];
        let mark = before.rfind("part_at(")?;
        let sub = &before[mark..];
        let s = sub.find("Sub::")? + 5;
        Some(sub[s..].chars().take_while(|c| c.is_alphanumeric()).collect())
    }

    /// D1268: a result picked from the search opens its page with the query kept; typing again, or Back, shows the results.
    #[test]
    fn a_picked_result_shows_its_page_until_the_query_changes() {
        use super::shows_page;
        assert!(shows_page("", None), "no search: the page");
        assert!(!shows_page("arşiv", None), "a search: the results");
        assert!(shows_page("arşiv", Some("arşiv")), "a result picked for this query: its page");
        assert!(!shows_page("arşivler", Some("arşiv")), "the query changed since: the results again");
    }

    /// Back in Settings (review findings): from a picked result to the results; with the results themselves on screen, out of
    /// Settings (the tab's own Back), not up a level nobody sees; else up a level.
    #[test]
    fn back_goes_to_the_results_then_out_of_them_and_otherwise_up() {
        use super::{BackStep, back_step};
        use crate::settings_nav::{Cat, Place, Sub};
        let sub = Place::sub(Sub::FilesCopy);
        assert_eq!(back_step("kopya", Some("kopya"), sub), BackStep::Results);
        assert_eq!(back_step("kopya", None, sub), BackStep::Leave, "the results are on screen");
        assert_eq!(back_step("", None, sub), BackStep::To(Place::cat(Cat::Files)));
        assert_eq!(back_step("", None, Place::cat(Cat::Files)), BackStep::Leave);
        // a box cleared since a result was picked: that pick is over
        assert_eq!(super::result_for_now("", Some("kopya")), None);
        assert_eq!(super::result_for_now("kopya", Some("kopya")).as_deref(), Some("kopya"));
    }

    /// Issue 3166: Enter in the search box, or a click into it, brings the results back after a result was picked; typing and leaving
    /// the box do not.
    #[test]
    fn enter_and_a_click_in_the_search_box_show_the_results_again() {
        use gpui_kit::component::input::InputEvent;
        assert!(super::shows_results_again(&InputEvent::PressEnter { secondary: false, shift: false }));
        assert!(super::shows_results_again(&InputEvent::Focus));
        assert!(!super::shows_results_again(&InputEvent::Change));
        assert!(!super::shows_results_again(&InputEvent::Blur));
    }

    /// The subs named in a function's marks (`part_at`, `note_as`), from its source.
    fn marked_subs(src: &str, func: &str) -> Vec<String> {
        let start = src.find(&format!("fn {func}(")).unwrap_or_else(|| panic!("fn {func}"));
        let end = src[start..].find("\n}").map_or(src.len(), |e| start + e);
        let body = &src[start..end];
        let mut out = Vec::new();
        for mark in ["part_at(", "note_as("] {
            for (i, _) in body.match_indices(mark) {
                let rest = &body[i..];
                let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
                if let Some(at) = line.find("Sub::") {
                    out.push(line[at + 5..].chars().take_while(|c| c.is_alphanumeric()).collect());
                }
            }
        }
        out
    }

    /// Nothing is lost when the pages are split: every sub-page a page's rows are marked for is one the page gives rows to
    /// (`SOURCES`; a part for a sub-page not listed there would never be drawn), and every sub-page has rows from some page.
    #[test]
    fn every_marked_row_is_drawn_and_no_sub_page_is_empty() {
        use super::{PAGES, Page, sources_of};
        use crate::settings_nav::SUBS;
        let view = include_str!("settings_view.rs");
        let dock = include_str!("dock_page.rs");
        let name = |sub: crate::settings_nav::Sub| format!("{sub:?}");
        for (func, src, page) in [
            ("general", view, Page::General),
            ("files", view, Page::Files),
            ("advanced", view, Page::Advanced),
            ("look", view, Page::Look),
            ("build_page", view, Page::Advanced),
        ] {
            let fed: Vec<String> = sources_of(page).into_iter().map(name).collect();
            for sub in marked_subs(src, func) {
                assert!(fed.contains(&sub), "fn {func} marks rows for {sub}, which {page:?} does not give rows to: they would never show");
            }
        }
        for sec in crate::dock_page::Section::ALL {
            assert!(sources_of(Page::Dock).contains(&sec.sub()), "{sec:?}");
        }
        let _ = dock;
        let fed: std::collections::HashSet<_> = PAGES.iter().flat_map(|x| sources_of(x.0)).collect();
        for info in &SUBS {
            assert!(fed.contains(&info.sub), "{:?} gets rows from no page: an empty page in the list", info.sub);
        }
    }

    #[test]
    fn a_heading_that_repeats_its_sub_page_name_is_not_drawn_and_one_that_says_more_is() {
        use super::heading_repeats;
        assert!(heading_repeats("Sağ tık menüsü", "Sağ tık menüsü"));
        assert!(heading_repeats("Ana sayfa", "Ana Sayfa"), "case does not matter");
        assert!(heading_repeats("SOL ADA", "Dock: sol ada"), "a part of the name");
        assert!(heading_repeats("Davranışlar", "Davranış"), "the name is a part of it");
        assert!(heading_repeats("Tema", "Tema ve renkler"));
        assert!(!heading_repeats("Sürücüler", "Kenar çubuğu"));
        assert!(!heading_repeats("Deneysel", "Windows ile bütünleşme"));
        assert!(!heading_repeats("Yazı", "Tema ve renkler"));
    }

    #[test]
    fn every_heading_of_the_appearance_page_lands_on_its_sub_page() {
        use super::AppearanceGroup as G;
        use crate::settings_nav::Sub;
        let want = [
            (G::Theme, Sub::AppearanceTheme),
            (G::Text, Sub::AppearanceTheme),
            (G::Window, Sub::AppearanceWindow),
            (G::Tabs, Sub::Tabs),
            (G::Toolbar, Sub::AppearanceBars),
            (G::Sidebar, Sub::AppearanceSidebar),
            (G::Files, Sub::FilesView),
            (G::Preview, Sub::FilesPreview),
            (G::Home, Sub::AppearanceHome),
        ];
        assert_eq!(want.len(), G::ALL.len());
        for (g, sub) in want {
            assert_eq!(g.sub(), sub);
            assert!(super::sources_of(super::Page::Appearance).contains(&sub), "{sub:?} is not fed by the Appearance page");
        }
    }

    #[test]
    fn the_settings_people_looked_for_elsewhere_are_on_the_sub_page_they_belong_to() {
        let on = |func: &str, title: &str| sub_in_source(func, title);
        // Discord, Dugl: the context menu's switches are with the context menu now, not among the tabs
        assert_eq!(on("general", "Sağ tık menüsünde her zaman tüm komutlar").as_deref(), Some("ContextMenu"));
        assert_eq!(on("general", "Benzer komutlar satırın yanında düğme olarak").as_deref(), Some("ContextMenu"));
        assert_eq!(on("general", "Sekmelerde kapatma düğmesi").as_deref(), Some("Tabs"));
        assert_eq!(on("general", "Dil"), None, "the language stays on the page's own sub-page");
        assert_eq!(on("files", "Arşivleri klasör gibi aç").as_deref(), Some("FilesArchives"));
        assert_eq!(on("files", "Hızlı arama dizini").as_deref(), Some("FileSearch"));
        assert_eq!(on("files", "Boyut biçimi").as_deref(), Some("GeneralLanguage"));
        assert_eq!(on("files", "Silmeden önce onay iste").as_deref(), Some("FilesDelete"));
        assert_eq!(on("advanced", "Windows kabuğu olarak glassui (deneysel)").as_deref(), Some("Integration"));
        assert_eq!(on("advanced", "Kopyaları doğrula").as_deref(), Some("FilesCopy"));
        assert_eq!(on("advanced", "Günlük dosyası").as_deref(), Some("Diagnostics"));
        assert_eq!(on("advanced", "Ayarları dışa aktar").as_deref(), Some("GeneralBackup"));
        // (review: DirectLook's window settings had landed on İçerik)
        assert_eq!(on("look", "Her zaman üstte"), None, "a window setting stays on DirectLook › Pencere");
        assert_eq!(on("look", "Videoları döngüde oynat").as_deref(), Some("LookContent"));
        assert_eq!(on("look", "Önizlenecek uzantılar").as_deref(), Some("LookTypes"));
    }

    #[test]
    fn shell_prompt_warns_when_shell_app_runtime_is_missing() {
        let with_rt = super::shell_prompt_body(true);
        let without_rt = super::shell_prompt_body(false);
        assert!(!with_rt.contains("ShellAppRuntime.exe"));
        assert!(without_rt.contains("ShellAppRuntime.exe"));
    }
}
