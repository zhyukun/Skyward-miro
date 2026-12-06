//! The browser's menu: what the toolbar's mark opens, ten cells to a page,
//! as the stock browser lays it out.

use crate::app::own;
use crate::lang::Text;

/// What a cell of the menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAct {
    /// Keep the page read as it came, in the downloads.
    Save,
    /// 隐身 on and off again.
    Private,
    /// The page that clears what the browser kept.
    Clear,
    /// The page that picks the identity a site is told.
    Identity,
    /// The page that offers the files a page names.
    Sniff,
    /// The page that lists the pages saved in the downloads.
    Offline,
    /// The page that lists the sites treated in ways of their own.
    Sites,
    /// The page whose sliders shape the address bar.
    Look,
    /// The group of the settings that says what this build is.
    About,
    /// Turn the night colours on, or off.
    Night,
    /// Show one of the three lists: the bookmarks, the history, the
    /// downloads.
    Lists(usize),
    /// Keep the address the bar shows.
    Bookmark,
    /// Keep the address where it can be pasted again.
    Copy,
    /// Read the address again.
    Reload,
    /// Back to the address page.
    Home,
    /// The recovery's toolbox.
    Toolbox,
    /// Read the page with nothing around it.
    Reader,
    /// SkyDownload's own page.
    Downloads,
    /// The browser's own settings.
    Settings,
    /// Leave the menu for the page it was opened on.
    Close,
    /// A cell that has nothing behind it yet.
    Soon,
}

/// A cell of the menu.
pub struct MenuItem {
    pub name: Text,
    pub act: MenuAct,
}

/// How many cells a page of the menu holds, across and down.
pub const MENU_COLS: usize = 5;
pub const MENU_ROWS: usize = 2;
/// How many pages of them there are.
pub const MENU_PAGES: usize = 3;

/// The menu itself: what the stock browser offers on its four pages, less
/// what this one has no way of doing, and the rest of them marked as not
/// there yet rather than left out.
pub const MENU: [[MenuItem; MENU_COLS]; MENU_PAGES * MENU_ROWS] = [
    [
        MenuItem { name: own("夜间模式", "夜間模式", "Night"), act: MenuAct::Night },
        MenuItem { name: own("书签", "書籤", "Bookmarks"), act: MenuAct::Lists(0) },
        MenuItem { name: own("历史", "歷史", "History"), act: MenuAct::Lists(1) },
        MenuItem { name: own("下载", "下載", "Downloads"), act: MenuAct::Lists(2) },
        MenuItem { name: own("隐身", "隱身", "Private"), act: MenuAct::Private },
    ],
    [
        MenuItem { name: own("复制链接", "複製連結", "Copy link"), act: MenuAct::Copy },
        MenuItem { name: own("添加书签", "加入書籤", "Add bookmark"), act: MenuAct::Bookmark },
        MenuItem { name: own("刷新", "重新整理", "Reload"), act: MenuAct::Reload },
        MenuItem { name: own("主页", "首頁", "Home"), act: MenuAct::Home },
        MenuItem { name: own("工具箱", "工具箱", "Toolbox"), act: MenuAct::Toolbox },
    ],
    [
        MenuItem { name: own("阅读模式", "閱讀模式", "Reader"), act: MenuAct::Reader },
        MenuItem { name: own("设置", "設定", "Settings"), act: MenuAct::Settings },
        MenuItem { name: own("页内查找", "頁內尋找", "Find in page"), act: MenuAct::Soon },
        MenuItem { name: own("保存网页", "儲存網頁", "Save page"), act: MenuAct::Save },
        MenuItem { name: own("离线页面", "離線頁面", "Offline page"), act: MenuAct::Offline },
    ],
    [
        MenuItem { name: own("标记广告", "標記廣告", "Mark ad"), act: MenuAct::Soon },
        MenuItem { name: own("网站设定", "網站設定", "Site settings"), act: MenuAct::Sites },
        MenuItem { name: own("浏览器标识", "瀏覽器識別", "Identity"), act: MenuAct::Identity },
        MenuItem { name: own("清除数据", "清除資料", "Clear data"), act: MenuAct::Clear },
        MenuItem { name: own("关闭", "關閉", "Close"), act: MenuAct::Close },
    ],
    [
        MenuItem { name: own("源码", "原始碼", "Source"), act: MenuAct::Soon },
        MenuItem { name: own("夜间配色", "夜間配色", "Night colours"), act: MenuAct::Soon },
        MenuItem { name: own("定制外观", "自訂外觀", "Customise"), act: MenuAct::Look },
        MenuItem { name: own("定制菜单", "自訂選單", "Custom menu"), act: MenuAct::Soon },
        MenuItem { name: own("脚本", "腳本", "Scripts"), act: MenuAct::Soon },
    ],
    [
        MenuItem { name: own("样式", "樣式", "Styles"), act: MenuAct::Soon },
        MenuItem { name: own("打印", "列印", "Print"), act: MenuAct::Soon },
        MenuItem { name: own("嗅探", "嗅探", "Sniff"), act: MenuAct::Sniff },
        MenuItem { name: own("下载列表", "下載清單", "Download list"), act: MenuAct::Downloads },
        MenuItem { name: own("关于", "關於", "About"), act: MenuAct::About },
    ],
];

/// The words the menu adds to the browser's own.
pub const BROWSE_MENU: Text = own("浏览器 · 菜单", "瀏覽器 · 選單", "Browser · Menu");
pub const BROWSE_SOON: Text = own("这一项还没做", "這一項還沒做", "Not done yet");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Action, App, Screen};
    use crate::app::testing::*;

    #[test]
    fn the_menu_turns_a_page_at_a_time() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserMenu, W, H, PPD);
        tap(&mut app, &f, &i, Action::MenuPage(2));
        assert_eq!(app.state.menu_page, 2, "the third page shows");
        app.act(Action::MenuPage(MENU_PAGES), 0);
        assert_eq!(app.state.menu_page, 2, "a page that is not there is not shown");
    }

    #[test]
    fn a_cell_opens_the_page_it_stands_for() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserMenu, W, H, PPD);
        // The bookmarks, the first page's second cell.
        tap(&mut app, &f, &i, Action::MenuDo(1));
        assert_eq!(app.screen(), Screen::BrowserLists);
        assert_eq!(app.state.lists, 0, "the bookmarks show");
        let mut app = App::new(Screen::BrowserMenu, W, H, PPD);
        // The toolbox, the first page's last cell.
        tap(&mut app, &f, &i, Action::MenuDo(9));
        assert_eq!(app.screen(), Screen::Toolbox);
        // The sliders, the third page's third cell, and the about group a
        // page further on.
        let mut app = App::new(Screen::BrowserMenu, W, H, PPD);
        app.state.menu_page = 2;
        app.refresh();
        tap(&mut app, &f, &i, Action::MenuDo(22));
        assert_eq!(app.screen(), Screen::BrowserLook);
        let mut app = App::new(Screen::BrowserMenu, W, H, PPD);
        app.state.menu_page = 2;
        app.refresh();
        tap(&mut app, &f, &i, Action::MenuDo(29));
        assert_eq!(app.screen(), Screen::BrowserSet(4));
    }

    #[test]
    fn a_cell_with_nothing_behind_it_says_so() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserMenu, W, H, PPD);
        // Source, the third page's first cell.
        app.state.menu_page = 2;
        app.refresh();
        tap(&mut app, &f, &i, Action::MenuDo(20));
        assert_eq!(app.screen(), Screen::BrowserMenu, "the menu stays open");
        assert_eq!(toast(&app), Some(app.state.lang.pick(BROWSE_SOON)));
    }
}
