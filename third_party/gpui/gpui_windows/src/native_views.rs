use std::{
    any::Any,
    cell::{Cell, RefCell},
    ffi::c_void,
    ptr::NonNull,
    rc::{Rc, Weak},
    sync::Once,
};

use gpui::{
    Corners, KeyDownEvent, MouseButton, MouseDownEvent, MouseUpEvent,
    NativeViewDevicePlacement as NativeViewPlacement, NativeViewId, NativeViewRole,
    NavigationDirection, Pixels, PlatformInput, Point, Scene,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::Threading::GetCurrentThreadId,
        UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::*,
};

use crate::*;

type HitTestCallback = Box<dyn FnMut(Point<Pixels>) -> Option<NativeViewId>>;
type FocusedCallback = Box<dyn FnMut(NativeViewId)>;
type KeyDownBeforeCallback = Box<dyn FnMut(KeyDownEvent) -> bool>;

const NATIVE_VIEW_HOST_CLASS_NAME: PCWSTR = w!("Zed::NativeViewHost");

#[derive(Clone, Copy)]
struct AttachedView {
    id: NativeViewId,
    role: NativeViewRole,
    host: HWND,
    view: HWND,
    container: HWND,
    original_parent: Option<HWND>,
    original_owner: Option<HWND>,
    original_style: isize,
    original_ex_style: isize,
    corners: Corners<Pixels>,
    placement: Option<NativeViewPlacement>,
}

#[derive(Default)]
pub(crate) struct NativeViews {
    views: RefCell<Vec<AttachedView>>,
    stacked: RefCell<Vec<NativeViewId>>,
    focused: Cell<Option<NativeViewId>>,
    buttons_pressed_in_view: RefCell<Vec<MouseButton>>,
    hit_test: Cell<Option<HitTestCallback>>,
    focused_callback: Cell<Option<FocusedCallback>>,
    key_down_before: Cell<Option<KeyDownBeforeCallback>>,
    host_owner: Cell<Option<HWND>>,
}

pub(crate) struct NativeViewAttachment {
    window: Weak<WindowsWindowInner>,
    id: NativeViewId,
}

impl Drop for NativeViewAttachment {
    fn drop(&mut self) {
        if let Some(window) = self.window.upgrade() {
            window.native_views.detach(window.hwnd(), self.id);
        }
    }
}

pub(crate) enum NativeViewRoute {
    View(NativeViewId),
    Window,
}

impl NativeViews {
    pub(crate) fn set_hit_test_callback(&self, callback: HitTestCallback) {
        self.hit_test.set(Some(callback));
    }

    pub(crate) fn set_focused_callback(&self, callback: Box<dyn FnMut(NativeViewId)>) {
        self.focused_callback.set(Some(callback));
    }

    pub(crate) fn set_key_down_before_callback(
        &self,
        callback: Box<dyn FnMut(KeyDownEvent) -> bool>,
    ) {
        self.key_down_before.set(Some(callback));
    }

    pub(crate) fn attach(
        &self,
        window: &Rc<WindowsWindowInner>,
        id: NativeViewId,
        view: NonNull<c_void>,
    ) -> Option<Box<dyn Any>> {
        self.attach_as(window, id, view, NativeViewRole::Embedded)
    }

    pub(crate) fn attach_as(
        &self,
        window: &Rc<WindowsWindowInner>,
        id: NativeViewId,
        view: NonNull<c_void>,
        role: NativeViewRole,
    ) -> Option<Box<dyn Any>> {
        let parent = window.hwnd();
        let view = HWND(view.as_ptr());
        if !unsafe { IsWindow(Some(view)) }.as_bool() || view == parent {
            log::error!("a native view must be a live window other than its GPUI window");
            return None;
        }
        if unsafe { GetWindowThreadProcessId(view, None) } != unsafe { GetCurrentThreadId() } {
            log::error!("a native view must belong to the GPUI window's thread");
            return None;
        }
        if unsafe { IsChild(view, parent) }.as_bool() {
            log::error!("a native view can't contain its own GPUI window");
            return None;
        }
        if self
            .views
            .borrow()
            .iter()
            .any(|attached| attached.view == view)
        {
            log::error!("a native view is already attached to this window");
            return None;
        }
        if role == NativeViewRole::HostedPopup {
            return self.attach_hosted_popup(window, id, view);
        }
        register_native_view_host_class();
        let container = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                NATIVE_VIEW_HOST_CLASS_NAME,
                None,
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(module_instance()),
                None,
            )
        };
        let container = match container {
            Ok(container) => container,
            Err(error) => {
                log::error!("creating a native view host window: {error}");
                return None;
            }
        };
        let original_parent = unsafe { GetAncestor(view, GA_PARENT) };
        let original_parent = (!original_parent.is_invalid()
            && original_parent != unsafe { GetDesktopWindow() })
        .then_some(original_parent);
        let original_style = unsafe { get_window_long(view, GWL_STYLE) };
        let child_style =
            (original_style & !(WS_POPUP.0 as isize)) | (WS_CHILD.0 | WS_CLIPSIBLINGS.0) as isize;
        unsafe {
            ShowWindow(view, SW_HIDE).ok().ok();
            set_window_long(view, GWL_STYLE, child_style);
        }
        if let Err(error) = unsafe { SetParent(view, Some(container)) } {
            log::error!("moving a native view into its GPUI window: {error}");
            unsafe {
                set_window_long(view, GWL_STYLE, original_style);
                DestroyWindow(container).ok();
            }
            return None;
        }
        unsafe {
            SetWindowPos(
                view,
                None,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            )
            .ok();
        }
        if let Some(root) = original_parent
            .map(|parent| unsafe { GetAncestor(parent, GA_ROOT) })
            .filter(|root| !root.is_invalid())
        {
            self.host_owner.set(Some(root));
        }
        self.views.borrow_mut().push(AttachedView {
            id,
            role: NativeViewRole::Embedded,
            host: parent,
            view,
            container,
            original_parent,
            original_owner: None,
            original_style,
            original_ex_style: 0,
            corners: Corners::default(),
            placement: None,
        });
        Some(Box::new(NativeViewAttachment {
            window: Rc::downgrade(window),
            id,
        }))
    }

    fn attach_hosted_popup(
        &self,
        window: &Rc<WindowsWindowInner>,
        id: NativeViewId,
        view: HWND,
    ) -> Option<Box<dyn Any>> {
        let parent = window.hwnd();
        let original_parent = unsafe { GetAncestor(view, GA_PARENT) };
        let top_level =
            original_parent.is_invalid() || original_parent == unsafe { GetDesktopWindow() };
        if !top_level {
            log::error!("a hosted popup must be an engine-owned top-level window");
            return None;
        }
        let original_owner = unsafe { GetWindow(view, GW_OWNER) }
            .ok()
            .filter(|owner| !owner.is_invalid());
        let original_style = unsafe { get_window_long(view, GWL_STYLE) };
        let original_ex_style = unsafe { get_window_long(view, GWL_EXSTYLE) };
        unsafe {
            ShowWindow(view, SW_HIDE).ok().ok();
            set_window_long(
                view,
                GWL_EXSTYLE,
                original_ex_style | WS_EX_NOACTIVATE.0 as isize,
            );
            set_window_long(view, GWLP_HWNDPARENT, parent.0 as isize);
        }
        self.views.borrow_mut().push(AttachedView {
            id,
            role: NativeViewRole::HostedPopup,
            host: parent,
            view,
            container: HWND::default(),
            original_parent: None,
            original_owner,
            original_style,
            original_ex_style,
            corners: Corners::default(),
            placement: None,
        });
        Some(Box::new(NativeViewAttachment {
            window: Rc::downgrade(window),
            id,
        }))
    }

    pub(crate) fn set_corner_radius(&self, id: NativeViewId, corners: Corners<Pixels>) {
        let snapshot = {
            let mut views = self.views.borrow_mut();
            let Some(attached) = views.iter_mut().find(|attached| attached.id == id) else {
                return;
            };
            if attached.corners == corners {
                return;
            }
            attached.corners = corners;
            (
                attached.role,
                attached.host,
                attached.view,
                attached.placement,
            )
        };
        if snapshot.0 == NativeViewRole::HostedPopup {
            apply_hosted(snapshot.1, snapshot.2, corners, snapshot.3);
        }
    }

    pub(crate) fn follow_host(&self, window: HWND) {
        let minimized = unsafe { IsIconic(window).as_bool() };
        let hosted: Vec<(HWND, HWND, Corners<Pixels>, Option<NativeViewPlacement>)> = self
            .views
            .borrow()
            .iter()
            .filter(|attached| {
                attached.role == NativeViewRole::HostedPopup
                    && attached.host == window
                    && is_still_hosted(attached)
            })
            .map(|attached| {
                (
                    attached.host,
                    attached.view,
                    attached.corners,
                    attached.placement,
                )
            })
            .collect();
        for (host, view, corners, placement) in hosted {
            if minimized {
                unsafe { ShowWindow(view, SW_HIDE).ok().ok() };
            } else if placement.is_some() {
                apply_hosted(host, view, corners, placement);
            }
        }
    }

    pub(crate) fn hide_hosted(&self, window: HWND) {
        let views: Vec<HWND> = self
            .views
            .borrow()
            .iter()
            .filter(|attached| {
                attached.role == NativeViewRole::HostedPopup && attached.host == window
            })
            .map(|attached| attached.view)
            .collect();
        for view in views {
            unsafe { ShowWindow(view, SW_HIDE).ok().ok() };
        }
    }

    pub(crate) fn detach(&self, window: HWND, id: NativeViewId) {
        let removed = {
            let mut views = self.views.borrow_mut();
            let Some(index) = views.iter().position(|attached| attached.id == id) else {
                return;
            };
            views.remove(index)
        };
        self.stacked.borrow_mut().retain(|stacked| *stacked != id);
        if self.focused.get() == Some(id) {
            self.focused.set(None);
        }
        release_view(window, removed);
    }

    pub(crate) fn detach_all(&self, window: HWND) {
        let views = std::mem::take(&mut *self.views.borrow_mut());
        self.stacked.borrow_mut().clear();
        self.focused.set(None);
        for attached in views {
            release_view(window, attached);
        }
    }

    pub(crate) fn release_owned_host_windows(&self, window: HWND) {
        let new_owner = self
            .host_owner
            .get()
            .filter(|owner| *owner != window && unsafe { IsWindow(Some(*owner)) }.as_bool());
        for owned in host_windows_owned_by(window) {
            unsafe {
                match new_owner {
                    Some(owner) => {
                        set_window_long(owned, GWLP_HWNDPARENT, owner.0 as isize);
                    }
                    None => {
                        ShowWindow(owned, SW_HIDE).ok().ok();
                        set_window_long(owned, GWLP_HWNDPARENT, 0);
                    }
                }
            }
        }
    }

    pub(crate) fn scene_drawn(&self, scene: &Scene) {
        if self.views.borrow().is_empty() {
            return;
        }
        let mut shown_order = Vec::new();
        let mut placements = Vec::new();
        for native_view in scene.attached_native_views() {
            if shown_order.contains(&native_view.id) {
                continue;
            }
            if let Some(placement) = NativeViewPlacement::new(native_view, i32::saturating_sub) {
                shown_order.push(native_view.id);
                placements.push((native_view.id, placement));
            }
        }
        let mut changes = Vec::new();
        let mut hosted_changes = Vec::new();
        {
            let mut views = self.views.borrow_mut();
            for attached in views.iter_mut() {
                let placement = placements
                    .iter()
                    .find(|(id, _)| *id == attached.id)
                    .map(|(_, placement)| *placement)
                    .filter(|_| is_still_hosted(attached));
                if attached.placement != placement {
                    attached.placement = placement;
                    match attached.role {
                        NativeViewRole::Embedded => {
                            changes.push((attached.container, attached.view, placement));
                        }
                        NativeViewRole::HostedPopup => {
                            hosted_changes.push((
                                attached.host,
                                attached.view,
                                attached.corners,
                                placement,
                            ));
                        }
                    }
                }
            }
        }
        for (container, view, placement) in changes {
            apply_placement(container, view, placement);
        }
        for (host, view, corners, placement) in hosted_changes {
            apply_hosted(host, view, corners, placement);
        }
        let restack = *self.stacked.borrow() != shown_order;
        if restack {
            let containers = shown_order
                .iter()
                .filter_map(|id| self.container_of(*id))
                .collect::<Vec<_>>();
            for container in containers {
                unsafe {
                    SetWindowPos(
                        container,
                        Some(HWND_TOP),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    )
                    .ok();
                }
            }
            *self.stacked.borrow_mut() = shown_order;
        }
    }

    fn container_of(&self, id: NativeViewId) -> Option<HWND> {
        self.views
            .borrow()
            .iter()
            .find(|attached| attached.id == id)
            .filter(|attached| attached.role == NativeViewRole::Embedded)
            .map(|attached| attached.container)
    }

    pub(crate) fn is_hosted(&self, id: NativeViewId) -> bool {
        self.views
            .borrow()
            .iter()
            .any(|attached| attached.id == id && is_still_hosted(attached))
    }

    pub(crate) fn view_of(&self, id: NativeViewId) -> Option<HWND> {
        self.views
            .borrow()
            .iter()
            .find(|attached| attached.id == id && is_still_hosted(attached))
            .map(|attached| attached.view)
    }

    pub(crate) fn placement_of(&self, id: NativeViewId) -> Option<NativeViewPlacement> {
        self.views
            .borrow()
            .iter()
            .find(|attached| attached.id == id)
            .and_then(|attached| attached.placement)
    }

    pub(crate) fn view_containing(&self, hwnd: HWND) -> Option<NativeViewId> {
        if hwnd.is_invalid() {
            return None;
        }
        self.views
            .borrow()
            .iter()
            .filter(|attached| attached.role == NativeViewRole::Embedded)
            .find(|attached| {
                attached.view == hwnd
                    || attached.container == hwnd
                    || (!attached.container.is_invalid()
                        && unsafe { IsChild(attached.container, hwnd) }.as_bool())
            })
            .map(|attached| attached.id)
    }

    fn focus_in_any_view(&self, focus: HWND) -> bool {
        if focus.is_invalid() {
            return false;
        }
        self.views
            .borrow()
            .iter()
            .any(|attached| match attached.role {
                NativeViewRole::Embedded => {
                    !attached.container.is_invalid()
                        && (focus == attached.container
                            || unsafe { IsChild(attached.container, focus) }.as_bool())
                }
                NativeViewRole::HostedPopup => {
                    focus == attached.view || unsafe { IsChild(attached.view, focus) }.as_bool()
                }
            })
    }

    pub(crate) fn set_focused(&self, window: HWND, id: Option<NativeViewId>) {
        self.focused.set(id);
        let focus = unsafe { GetFocus() };
        match id.and_then(|id| self.view_of(id)) {
            Some(view) => {
                if focus != view && !unsafe { IsChild(view, focus) }.as_bool() {
                    unsafe { SetFocus(Some(view)).ok() };
                }
            }
            None => {
                if self.focus_in_any_view(focus) {
                    unsafe { SetFocus(Some(window)).ok() };
                }
            }
        }
    }

    pub(crate) fn hit_test(&self, position: Point<Pixels>) -> Option<NativeViewId> {
        let mut callback = self.hit_test.take()?;
        let id = callback(position);
        let replaced = self.hit_test.take();
        self.hit_test.set(replaced.or(Some(callback)));
        id.filter(|id| self.placement_of(*id).is_some())
    }

    pub(crate) fn has_mouse_capture(&self) -> Option<NativeViewId> {
        self.view_containing(unsafe { GetCapture() })
    }

    pub(crate) fn notify_focused(&self, id: NativeViewId) {
        if self.focused.get() == Some(id) {
            return;
        }
        let Some(mut callback) = self.focused_callback.take() else {
            return;
        };
        callback(id);
        let replaced = self.focused_callback.take();
        self.focused_callback.set(replaced.or(Some(callback)));
    }

    pub(crate) fn offer_key_down(&self, event: KeyDownEvent) -> bool {
        let Some(mut callback) = self.key_down_before.take() else {
            return false;
        };
        let used = callback(event);
        let replaced = self.key_down_before.take();
        self.key_down_before.set(replaced.or(Some(callback)));
        used
    }

    pub(crate) fn note_button_down(&self, button: MouseButton) {
        let mut pressed = self.buttons_pressed_in_view.borrow_mut();
        if !pressed.contains(&button) {
            pressed.push(button);
        }
    }

    pub(crate) fn take_button_up(&self, button: MouseButton) -> bool {
        let mut pressed = self.buttons_pressed_in_view.borrow_mut();
        let count = pressed.len();
        pressed.retain(|pressed| *pressed != button);
        pressed.len() != count
    }
}

fn is_still_hosted(attached: &AttachedView) -> bool {
    match attached.role {
        NativeViewRole::Embedded => unsafe {
            IsWindow(Some(attached.view)).as_bool()
                && GetAncestor(attached.view, GA_PARENT) == attached.container
        },
        NativeViewRole::HostedPopup => unsafe {
            IsWindow(Some(attached.view)).as_bool()
                && IsWindow(Some(attached.host)).as_bool()
                && GetWindow(attached.view, GW_OWNER).ok() == Some(attached.host)
        },
    }
}

fn host_windows_owned_by(window: HWND) -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, windows: LPARAM) -> BOOL {
        let windows = unsafe { &mut *(windows.0 as *mut Vec<HWND>) };
        windows.push(hwnd);
        true.into()
    }
    let mut thread_windows = Vec::<HWND>::new();
    let listed = unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(collect),
            LPARAM(&mut thread_windows as *mut Vec<HWND> as isize),
        )
    };
    if !listed.as_bool() && thread_windows.is_empty() {
        log::warn!("listing this thread's windows to hand host pop-ups back failed");
    }
    thread_windows
        .into_iter()
        .filter(|owned| {
            unsafe { GetWindow(*owned, GW_OWNER) }.ok() == Some(window)
                && !is_gpui_or_system_window(*owned)
        })
        .collect()
}

fn is_gpui_or_system_window(hwnd: HWND) -> bool {
    let mut class_name = [0u16; 64];
    let length = unsafe { GetClassNameW(hwnd, &mut class_name) } as usize;
    let class_name = String::from_utf16_lossy(class_name.get(..length).unwrap_or_default());
    matches!(class_name.as_str(), "Zed::Window" | "IME" | "MSCTFIME UI")
}

fn release_view(window: HWND, attached: AttachedView) {
    if attached.role == NativeViewRole::HostedPopup {
        release_hosted_view(attached);
        return;
    }
    unsafe {
        let focus = GetFocus();
        let had_focus = IsWindow(Some(attached.container)).as_bool()
            && (focus == attached.container || IsChild(attached.container, focus).as_bool());
        let mut released = !is_still_hosted(&attached);
        if !released {
            ShowWindow(attached.view, SW_HIDE).ok().ok();
            set_window_long(
                attached.view,
                GWL_STYLE,
                attached.original_style & !(WS_VISIBLE.0 as isize),
            );
            let parent = attached
                .original_parent
                .filter(|parent| IsWindow(Some(*parent)).as_bool());
            SetParent(attached.view, parent).ok();
            if GetAncestor(attached.view, GA_PARENT) == attached.container {
                SetParent(attached.view, None).ok();
            }
            released = GetAncestor(attached.view, GA_PARENT) != attached.container;
            if released {
                SetWindowPos(
                    attached.view,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
                )
                .ok();
            } else {
                log::error!("a native view could not leave its GPUI window, so its host stays");
            }
        }
        if released && IsWindow(Some(attached.container)).as_bool() {
            DestroyWindow(attached.container).ok();
        }
        if had_focus && IsWindow(Some(window)).as_bool() && GetActiveWindow() == window {
            SetFocus(Some(window)).ok();
        }
    }
}

fn release_hosted_view(attached: AttachedView) {
    if !is_still_hosted(&attached) {
        return;
    }
    unsafe {
        ShowWindow(attached.view, SW_HIDE).ok().ok();
        let owner = attached
            .original_owner
            .filter(|owner| IsWindow(Some(*owner)).as_bool())
            .map_or(0, |owner| owner.0 as isize);
        set_window_long(attached.view, GWLP_HWNDPARENT, owner);
        set_window_long(attached.view, GWL_EXSTYLE, attached.original_ex_style);
        set_window_long(
            attached.view,
            GWL_STYLE,
            attached.original_style & !(WS_VISIBLE.0 as isize),
        );
        let _ = SetWindowRgn(attached.view, None, true);
        let after = GetWindow(attached.view, GW_OWNER)
            .ok()
            .filter(|owner| !owner.is_invalid());
        if after != attached.original_owner {
            log::error!("a hosted popup could not leave its GPUI window");
        }
    }
}

fn set_hosted_region(view: HWND, width: i32, height: i32, corners: Corners<Pixels>, scale: f32) {
    let radius = corners
        .top_left
        .as_f32()
        .max(corners.top_right.as_f32())
        .max(corners.bottom_right.as_f32())
        .max(corners.bottom_left.as_f32())
        * scale;
    unsafe {
        if radius <= 0.5 {
            let _ = SetWindowRgn(view, None, true);
        } else {
            let diameter = (radius * 2.0).round() as i32;
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter);
            let _ = SetWindowRgn(view, Some(region), true);
        }
    }
}

fn apply_hosted(
    host: HWND,
    view: HWND,
    corners: Corners<Pixels>,
    placement: Option<NativeViewPlacement>,
) {
    let Some(placement) = placement else {
        unsafe { ShowWindow(view, SW_HIDE).ok().ok() };
        return;
    };
    let [cx, cy, ..] = placement.container;
    let [vx, vy, width, height] = placement.view;
    if width <= 0 || height <= 0 {
        unsafe { ShowWindow(view, SW_HIDE).ok().ok() };
        return;
    }
    let mut origin = POINT::default();
    unsafe { ClientToScreen(host, &mut origin).ok().ok() };
    let scale = unsafe { GetDpiForWindow(host) } as f32 / 96.0;
    set_hosted_region(view, width, height, corners, scale.max(0.1));
    unsafe {
        SetWindowPos(
            view,
            None,
            origin.x + cx + vx,
            origin.y + cy + vy,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
        )
        .ok();
    }
}

fn apply_placement(container: HWND, view: HWND, placement: Option<NativeViewPlacement>) {
    let flags = SWP_NOACTIVATE | SWP_NOZORDER;
    unsafe {
        match placement {
            Some(placement) => {
                let [x, y, width, height] = placement.view;
                SetWindowPos(view, None, x, y, width, height, flags).ok();
                let [x, y, width, height] = placement.container;
                SetWindowPos(container, None, x, y, width, height, flags | SWP_SHOWWINDOW).ok();
            }
            None => {
                SetWindowPos(
                    container,
                    None,
                    0,
                    0,
                    0,
                    0,
                    flags | SWP_NOMOVE | SWP_NOSIZE | SWP_HIDEWINDOW,
                )
                .ok();
            }
        }
    }
}

fn module_instance() -> HINSTANCE {
    let mut module = HMODULE::default();
    let address = register_native_view_host_class as *const () as *const u16;
    unsafe {
        windows::Win32::System::LibraryLoader::GetModuleHandleExW(
            windows::Win32::System::LibraryLoader::GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                | windows::Win32::System::LibraryLoader::GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(address),
            &mut module,
        )
        .ok();
    }
    module.into()
}

fn register_native_view_host_class() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let class = WNDCLASSW {
            lpfnWndProc: Some(native_view_host_procedure),
            lpszClassName: NATIVE_VIEW_HOST_CLASS_NAME,
            hInstance: module_instance(),
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            ..Default::default()
        };
        unsafe { RegisterClassW(&class) };
    });
}

unsafe extern "system" fn native_view_host_procedure(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            unsafe {
                BeginPaint(hwnd, &mut paint);
                EndPaint(hwnd, &paint).ok().ok();
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub(crate) fn mouse_button_message(msg: u32, wparam: WPARAM) -> Option<(MouseButton, bool)> {
    let button = match msg {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP => MouseButton::Left,
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_RBUTTONUP => MouseButton::Right,
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK | WM_MBUTTONUP => MouseButton::Middle,
        WM_XBUTTONDOWN | WM_XBUTTONDBLCLK | WM_XBUTTONUP => match wparam.hiword() {
            XBUTTON1 => MouseButton::Navigate(NavigationDirection::Back),
            XBUTTON2 => MouseButton::Navigate(NavigationDirection::Forward),
            _ => return None,
        },
        _ => return None,
    };
    let down = matches!(
        msg,
        WM_LBUTTONDOWN
            | WM_LBUTTONDBLCLK
            | WM_RBUTTONDOWN
            | WM_RBUTTONDBLCLK
            | WM_MBUTTONDOWN
            | WM_MBUTTONDBLCLK
            | WM_XBUTTONDOWN
            | WM_XBUTTONDBLCLK
    );
    Some((button, down))
}

fn single_click_message(msg: u32) -> u32 {
    match msg {
        WM_LBUTTONDBLCLK => WM_LBUTTONDOWN,
        WM_RBUTTONDBLCLK => WM_RBUTTONDOWN,
        WM_MBUTTONDBLCLK => WM_MBUTTONDOWN,
        WM_XBUTTONDBLCLK => WM_XBUTTONDOWN,
        other => other,
    }
}

pub(crate) fn is_client_mouse_message(msg: u32) -> bool {
    (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&msg) && msg != WM_MOUSEWHEEL && msg != WM_MOUSEHWHEEL
}

impl WindowsWindowInner {
    pub(crate) fn route_native_view_message(&self, msg: &MSG) -> bool {
        if self.native_views.view_containing(msg.hwnd).is_none() {
            return false;
        }
        match msg.message {
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let Some(event) = self.key_down_event(msg.wParam, msg.lParam) else {
                    return false;
                };
                self.native_views.offer_key_down(event)
            }
            message if is_client_mouse_message(message) => {
                let mut client_point = POINT {
                    x: msg.lParam.signed_loword() as i32,
                    y: msg.lParam.signed_hiword() as i32,
                };
                unsafe {
                    MapWindowPoints(
                        Some(msg.hwnd),
                        Some(self.hwnd()),
                        std::slice::from_mut(&mut client_point),
                    );
                }
                self.route_view_mouse(msg, client_point)
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let mut client_point = POINT {
                    x: msg.lParam.signed_loword() as i32,
                    y: msg.lParam.signed_hiword() as i32,
                };
                unsafe { ScreenToClient(self.hwnd(), &mut client_point).ok().ok() };
                match self.native_view_route(client_point) {
                    NativeViewRoute::View(_) => false,
                    NativeViewRoute::Window => {
                        unsafe {
                            SendMessageW(
                                self.hwnd(),
                                msg.message,
                                Some(msg.wParam),
                                Some(msg.lParam),
                            )
                        };
                        true
                    }
                }
            }
            _ => false,
        }
    }

    fn native_view_route(&self, client_point: POINT) -> NativeViewRoute {
        let scale_factor = self.state.scale_factor.get();
        let position = logical_point(client_point.x as f32, client_point.y as f32, scale_factor);
        match self.native_views.hit_test(position) {
            Some(id)
                if self.native_views.placement_of(id).is_some_and(|placement| {
                    placement.contains(client_point.x, client_point.y)
                }) =>
            {
                NativeViewRoute::View(id)
            }
            _ => NativeViewRoute::Window,
        }
    }

    fn route_view_mouse(&self, msg: &MSG, client_point: POINT) -> bool {
        let button = mouse_button_message(msg.message, msg.wParam);
        let route = match self.native_views.has_mouse_capture() {
            Some(id) => NativeViewRoute::View(id),
            None => self.native_view_route(client_point),
        };
        match route {
            NativeViewRoute::Window => {
                if let Some((button, false)) = button {
                    self.native_views.take_button_up(button);
                }
                let lparam = LPARAM(
                    ((client_point.y as u16 as isize) << 16) | (client_point.x as u16 as isize),
                );
                let message = single_click_message(msg.message);
                unsafe { SendMessageW(self.hwnd(), message, Some(msg.wParam), Some(lparam)) };
                true
            }
            NativeViewRoute::View(id) => {
                let scale_factor = self.state.scale_factor.get();
                let position =
                    logical_point(client_point.x as f32, client_point.y as f32, scale_factor);
                match button {
                    Some((button, true)) => {
                        self.native_views.note_button_down(button);
                        let click_count = self.state.click_state.update(
                            button,
                            gpui::point(
                                gpui::DevicePixels(client_point.x),
                                gpui::DevicePixels(client_point.y),
                            ),
                        );
                        self.dispatch_input(PlatformInput::MouseDown(MouseDownEvent {
                            button,
                            position,
                            modifiers: current_modifiers(),
                            click_count,
                            first_mouse: false,
                        }));
                        self.native_views.notify_focused(id);
                    }
                    Some((button, false)) if self.native_views.take_button_up(button) => {
                        let click_count = self.state.click_state.current_count.get();
                        self.dispatch_input(PlatformInput::MouseUp(MouseUpEvent {
                            button,
                            position,
                            modifiers: current_modifiers(),
                            click_count,
                        }));
                    }
                    _ => {}
                }
                false
            }
        }
    }

    fn dispatch_input(&self, input: PlatformInput) {
        if let Some(mut callback) = self.state.callbacks.input.take() {
            callback(input);
            self.state.callbacks.input.set(Some(callback));
        }
    }
}
