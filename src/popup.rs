//! Barın yanında açılan pencerelerin ortak Win32 işleri.

use std::error::Error;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::winit_030::WinitWindowAccessor;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, CreateRoundRectRgn, RDW_INTERNALPAINT, RedrawWindow, SetWindowRgn};
use windows::Win32::System::Ole::RevokeDragDrop;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

pub async fn hwnd(window: &slint::Window) -> Result<HWND, Box<dyn Error>> {
    let window = window.winit_window().await?;
    match window.window_handle()?.as_raw() {
        RawWindowHandle::Win32(handle) => {
            let hwnd = HWND(handle.hwnd.get() as *mut _);
            crate::reader::guard(hwnd);
            Ok(hwnd)
        }
        _ => Err("Win32 penceresi değil".into()),
    }
}

/// Odağı almayan, Alt+Tab'da görünmeyen, hep üstte bir pencere yapar.
/// `click_through` ise fareyi altındakine geçirir. Göstermeden önce çağrılır.
pub fn prepare(hwnd: HWND, click_through: bool) {
    let mut style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
    if click_through {
        style |= WS_EX_TRANSPARENT;
    }
    unsafe {
        if !SetWindowSubclass(hwnd, Some(subclass), 2, style.0 as usize).as_bool() {
            crate::log("açılır pencere bağlanamadı");
        }
        no_backdrop(hwnd);
        // winit her pencereye dosya bırakmayı açar; bırakılanı kullanmıyoruz.
        let _ = RevokeDragDrop(hwnd);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE));
    }
}

/// winit saydam pencerede Windows'un arka bulanıklığını boş bir bölgeyle açar.
/// Bazı bilgisayarlarda, örneğin pencereleri buzlu yapan bir araç varken, bölge
/// sayılmaz ve pencerenin bütün boş yeri bulanık bir dikdörtgen olur. Saydamlığı
/// zaten kendimiz çizdiğimiz için hiçbirine gerek yok.
pub fn no_backdrop(hwnd: HWND) {
    let blur = DWM_BLURBEHIND { dwFlags: DWM_BB_ENABLE, fEnable: false.into(), ..Default::default() };
    let set = |what: DWMWINDOWATTRIBUTE, to: i32| {
        // Eski Windows'ta bu ayarlar yoktur, orada hata beklenir.
        let _ = unsafe { DwmSetWindowAttribute(hwnd, what, (&raw const to).cast(), 4) };
    };
    let _ = unsafe { DwmEnableBlurBehindWindow(hwnd, &blur) };
    set(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_NONE.0);
    set(DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED.0);
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE as i32);
}

/// Pencerenin yalnızca verilen parçası var olur; kalanına tıklamak altındaki
/// pencereye gider. Ölçüler pencerenin sol üst köşesine göre, fiziksel piksel.
pub fn clip(hwnd: HWND, x: i32, y: i32, width: i32, height: i32) {
    // Bölge Windows'a geçer, silinmez.
    unsafe { SetWindowRgn(hwnd, Some(CreateRectRgn(x, y, x + width, y + height)), true) };
}

/// `clip` gibi, ama iki ucu yarım daire.
pub fn clip_round(hwnd: HWND, x: i32, y: i32, width: i32, height: i32) {
    unsafe { SetWindowRgn(hwnd, Some(CreateRoundRectRgn(x, y, x + width, y + height, height, height)), true) };
}

/// Windows, katmanlı bir pencere yeniden görününce çizim istemez. Gizliyken
/// istenmiş bir çizim de bekler durur; ikisi birden pencereyi boş bırakır.
/// Gizlenen pencerenin görüntüsü de bellekte boşuna durmasın diye bırakılır.
pub fn visibility_changed(hwnd: HWND, changed: LPARAM) {
    // WM_WINDOWPOSCHANGED ile gelen yapı, mesaj boyunca geçerli.
    let pos = unsafe { &*(changed.0 as *const WINDOWPOS) };
    if pos.flags.contains(SWP_SHOWWINDOW) {
        let _ = unsafe { RedrawWindow(Some(hwnd), None, None, RDW_INTERNALPAINT) };
    } else if pos.flags.contains(SWP_HIDEWINDOW) {
        softbuffer::release(hwnd.0 as isize);
        crate::glass::hidden(hwnd);
    }
}

/// Pencereyi klavyeyi almadan görünür yapar. winit'in `show`u, klavye bizdeyse
/// onu yeni pencereye taşır ve açık olan menü "kullanıcı gitti" sanıp kapanır.
/// Zaten görünen pencerede bunu yapmaz, o yüzden ondan hemen önce çağrılır.
pub fn show_quietly(hwnd: HWND) {
    let _ = unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER) };
}

/// Klavyeyi pencereye verir ve önceden öndeki pencereyi döndürür.
pub fn take_keyboard(hwnd: HWND) -> HWND {
    unsafe {
        let before = GetForegroundWindow();
        if !SetForegroundWindow(hwnd).as_bool() || GetForegroundWindow() != hwnd {
            // Windows, son girdiyi gönderen sürece bu hakkı verir.
            crate::keys::nudge();
            if !SetForegroundWindow(hwnd).as_bool() {
                crate::log("klavye alınamadı");
            }
        }
        before
    }
}

/// Başka uygulamanın penceresini simge durumuna küçültür.
pub fn minimize(hwnd: HWND) {
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        if !IsHungAppWindow(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        } else {
            let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
        }
        if !IsIconic(hwnd).as_bool() {
            let _ = SendMessageTimeoutW(
                hwnd,
                WM_SYSCOMMAND,
                WPARAM(SC_MINIMIZE as usize),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                150,
                None,
            );
            if !IsIconic(hwnd).as_bool() {
                let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
            }
        }
    }
}

/// Başka uygulamanın penceresini öne getirir. Simge durumundaysa güvenilir
/// biçimde geri yükler (önceden ekranı kaplamışsa yine ekranı kaplayarak).
pub fn focus(hwnd: HWND) {
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        let _ = AllowSetForegroundWindow(ASFW_ANY);

        let is_minimized = |h: HWND| {
            if IsIconic(h).as_bool() {
                return true;
            }
            let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            GetWindowPlacement(h, &mut wp).is_ok() && wp.showCmd == SW_SHOWMINIMIZED.0 as u32
        };

        if is_minimized(hwnd) {
            if !IsHungAppWindow(hwnd).as_bool() {
                // `ShowWindow(SW_RESTORE)` WPF_RESTORETOMAXIMIZED bayrağına uyar.
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindowAsync(hwnd, SW_RESTORE);
            }
            if IsIconic(hwnd).as_bool() {
                let _ = SendMessageTimeoutW(
                    hwnd,
                    WM_SYSCOMMAND,
                    WPARAM(SC_RESTORE as usize),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    200,
                    None,
                );
                let _ = OpenIcon(hwnd);
            }
        }

        let popup = GetLastActivePopup(hwnd);
        let target = if !popup.is_invalid() && IsWindowVisible(popup).as_bool() { popup } else { hwnd };

        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);

        if GetForegroundWindow() != target {
            crate::keys::nudge();
            let current_tid = GetCurrentThreadId();
            let fg_hwnd = GetForegroundWindow();
            let fg_tid = if !fg_hwnd.is_invalid() { GetWindowThreadProcessId(fg_hwnd, None) } else { 0 };
            let target_tid = GetWindowThreadProcessId(target, None);

            let attach_fg = fg_tid != 0 && fg_tid != current_tid && AttachThreadInput(current_tid, fg_tid, true).as_bool();
            let attach_target = target_tid != 0
                && target_tid != current_tid
                && target_tid != fg_tid
                && AttachThreadInput(current_tid, target_tid, true).as_bool();

            let _ = BringWindowToTop(target);
            let _ = SetForegroundWindow(target);

            if attach_target {
                let _ = AttachThreadInput(current_tid, target_tid, false);
            }
            if attach_fg {
                let _ = AttachThreadInput(current_tid, fg_tid, false);
            }
        }

        if IsIconic(hwnd).as_bool() || GetForegroundWindow() != target {
            SwitchToThisWindow(target, true);
        }
    }
}

/// Klavye hâlâ bu penceredeyse eski pencereye geri verir.
pub fn return_keyboard(hwnd: HWND, before: HWND) {
    unsafe {
        // Az önce küçültülen pencere geri gelmesin.
        if GetForegroundWindow() == hwnd && !before.is_invalid() && before != hwnd && !IsIconic(before).as_bool() {
            let _ = SetForegroundWindow(before);
        }
    }
}

/// Kullanıcı başka pencereye geçince haber verir.
pub fn on_leave(hwnd: HWND, on_leave: fn()) {
    if !unsafe { SetWindowSubclass(hwnd, Some(leave_subclass), 3, on_leave as usize) }.as_bool() {
        crate::log("pencere etkinliği izlenemiyor");
    }
}

unsafe extern "system" fn leave_subclass(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, data: usize) -> LRESULT {
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    if msg == WM_ACTIVATE && wparam.0 & 0xffff == WA_INACTIVE as usize {
        // on_leave() içinde yazılan işlev adresi.
        let on_leave: fn() = unsafe { std::mem::transmute(data) };
        // Mesajın içinden pencere gizlemek Windows'u şaşırtır, sıraya koy. Sıra
        // gelene kadar pencere yeniden açılmış olabilir.
        let window = hwnd.0 as isize;
        crate::on_ui(move || {
            if unsafe { GetForegroundWindow() }.0 as isize != window {
                on_leave();
            }
        });
    }
    result
}

pub fn place(hwnd: HWND, x: i32, y: i32) {
    crate::glass::placed(hwnd, x, y);
    if let Err(e) = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE) } {
        crate::log(&format!("açılır pencere yerleştirilemedi: {e}"));
    }
}

unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, style: usize) -> LRESULT {
    match msg {
        WM_STYLECHANGING if wparam.0 as i32 == GWL_EXSTYLE.0 => {
            let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            let change = unsafe { &mut *(lparam.0 as *mut STYLESTRUCT) };
            change.styleNew = (change.styleNew | style as u32) & !WS_EX_APPWINDOW.0;
            return result;
        }
        WM_WINDOWPOSCHANGING => {
            let pos = unsafe { &mut *(lparam.0 as *mut WINDOWPOS) };
            pos.flags |= SWP_NOACTIVATE;
        }
        WM_WINDOWPOSCHANGED => visibility_changed(hwnd, lparam),
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
