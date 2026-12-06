#include "flutter_window.h"

#include <cwchar>
#include <optional>

#include "flutter/generated_plugin_registrant.h"
#include "resource.h"

FlutterWindow::FlutterWindow(const flutter::DartProject& project)
    : project_(project) {}

FlutterWindow::~FlutterWindow() {}

bool FlutterWindow::OnCreate() {
  if (!Win32Window::OnCreate()) {
    return false;
  }

  RECT frame = GetClientArea();

  // The size here must match the window dimensions to avoid unnecessary surface
  // creation / destruction in the startup path.
  flutter_controller_ = std::make_unique<flutter::FlutterViewController>(
      frame.right - frame.left, frame.bottom - frame.top, project_);
  // Ensure that basic setup of the controller was successful.
  if (!flutter_controller_->engine() || !flutter_controller_->view()) {
    return false;
  }
  RegisterPlugins(flutter_controller_->engine());

  taskbar_created_msg_ = ::RegisterWindowMessageW(L"TaskbarCreated");
  show_existing_msg_ = ::RegisterWindowMessageW(L"ORCSync_ShowExistingWindow");

  tray_channel_ =
      std::make_unique<flutter::MethodChannel<flutter::EncodableValue>>(
          flutter_controller_->engine()->messenger(),
          "com.orcsync.app/desktop_tray",
          &flutter::StandardMethodCodec::GetInstance());
  tray_channel_->SetMethodCallHandler(
      [this](const flutter::MethodCall<flutter::EncodableValue>& call,
             std::unique_ptr<flutter::MethodResult<flutter::EncodableValue>>
                 result) {
        if (call.method_name() == "showWindow") {
          RestoreWindow();
          result->Success();
        } else if (call.method_name() == "hideWindow") {
          HideToTray();
          result->Success();
        } else if (call.method_name() == "quitApp") {
          result->Success();
          ForceQuitNow();
        } else {
          result->NotImplemented();
        }
      });

  SetChildContent(flutter_controller_->view()->GetNativeWindow());
  InitTrayIcon();

  flutter_controller_->engine()->SetNextFrameCallback([&]() {
    this->Show();
  });

  // Flutter can complete the first frame before the "show window" callback is
  // registered. The following call ensures a frame is pending to ensure the
  // window is shown. It is a no-op if the first frame hasn't completed yet.
  flutter_controller_->ForceRedraw();

  return true;
}

void FlutterWindow::OnDestroy() {
  RemoveTrayIcon();
  tray_channel_.reset();
  if (flutter_controller_) {
    flutter_controller_ = nullptr;
  }

  Win32Window::OnDestroy();
}

void FlutterWindow::InitTrayIcon() {
  HWND hwnd = GetHandle();
  if (!hwnd || tray_added_) {
    return;
  }
  ZeroMemory(&tray_nid_, sizeof(tray_nid_));
  tray_nid_.cbSize = sizeof(NOTIFYICONDATAW);
  tray_nid_.hWnd = hwnd;
  tray_nid_.uID = kTrayIconId;
  tray_nid_.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
  tray_nid_.uCallbackMessage = kTrayCallbackMsg;
  tray_nid_.hIcon = static_cast<HICON>(
      ::LoadImageW(::GetModuleHandleW(nullptr), MAKEINTRESOURCEW(IDI_APP_ICON),
                   IMAGE_ICON, ::GetSystemMetrics(SM_CXSMICON),
                   ::GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR));
  if (!tray_nid_.hIcon) {
    tray_nid_.hIcon =
        ::LoadIconW(::GetModuleHandleW(nullptr), MAKEINTRESOURCEW(IDI_APP_ICON));
  }
  wcscpy_s(tray_nid_.szTip, L"ORCSync — Background Sync Active");
  tray_added_ = ::Shell_NotifyIconW(NIM_ADD, &tray_nid_) == TRUE;
}

void FlutterWindow::RemoveTrayIcon() {
  if (!tray_added_) {
    return;
  }
  ::Shell_NotifyIconW(NIM_DELETE, &tray_nid_);
  if (tray_nid_.hIcon) {
    ::DestroyIcon(tray_nid_.hIcon);
    tray_nid_.hIcon = nullptr;
  }
  tray_added_ = false;
}

void FlutterWindow::RestoreWindow() {
  HWND hwnd = GetHandle();
  if (!hwnd) {
    return;
  }
  ::ShowWindow(hwnd, ::IsIconic(hwnd) ? SW_RESTORE : SW_SHOW);
  ::SetForegroundWindow(hwnd);
}

void FlutterWindow::HideToTray() {
  HWND hwnd = GetHandle();
  if (!hwnd) {
    return;
  }
  InitTrayIcon();
  ::ShowWindow(hwnd, SW_HIDE);
  if (tray_added_ && !minimize_notice_shown_) {
    minimize_notice_shown_ = true;
    NOTIFYICONDATAW info_nid = tray_nid_;
    info_nid.uFlags = NIF_INFO;
    info_nid.dwInfoFlags = NIIF_INFO;
    wcscpy_s(info_nid.szInfoTitle, L"ORCSync is still running");
    wcscpy_s(
        info_nid.szInfo,
        L"Double-click the tray icon to reopen, or right-click to quit completely.");
    ::Shell_NotifyIconW(NIM_MODIFY, &info_nid);
  }
}

void FlutterWindow::ShowTrayContextMenu() {
  HWND hwnd = GetHandle();
  if (!hwnd) {
    return;
  }
  HMENU menu = ::CreatePopupMenu();
  if (!menu) {
    return;
  }
  ::AppendMenuW(menu, MF_STRING, kMenuOpenId, L"Open ORCSync");
  ::AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
  ::AppendMenuW(menu, MF_STRING, kMenuQuitId,
                L"Quit ORCSync (Stop Background Sync)");
  ::SetMenuDefaultItem(menu, kMenuOpenId, FALSE);

  POINT pt{};
  ::GetCursorPos(&pt);
  ::SetForegroundWindow(hwnd);
  ::TrackPopupMenuEx(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                     pt.x, pt.y, hwnd, nullptr);
  ::PostMessageW(hwnd, WM_NULL, 0, 0);
  ::DestroyMenu(menu);
}

void FlutterWindow::RequestFullQuit() {
  allow_exit_ = true;
  HWND hwnd = GetHandle();
  if (hwnd) {
    ::SetTimer(hwnd, kForceQuitTimerId, 2500, nullptr);
  }
  if (tray_channel_) {
    tray_channel_->InvokeMethod("requestQuit", nullptr);
  } else {
    ForceQuitNow();
  }
}

void FlutterWindow::ForceQuitNow() {
  allow_exit_ = true;
  HWND hwnd = GetHandle();
  if (hwnd) {
    ::KillTimer(hwnd, kForceQuitTimerId);
  }
  RemoveTrayIcon();
  if (hwnd) {
    ::DestroyWindow(hwnd);
  } else {
    ::PostQuitMessage(0);
  }
}

LRESULT
FlutterWindow::MessageHandler(HWND hwnd, UINT const message,
                              WPARAM const wparam,
                              LPARAM const lparam) noexcept {
  // Give Flutter, including plugins, an opportunity to handle window messages.
  if (flutter_controller_) {
    std::optional<LRESULT> result =
        flutter_controller_->HandleTopLevelWindowProc(hwnd, message, wparam,
                                                      lparam);
    if (result) {
      return *result;
    }
  }

  if (show_existing_msg_ != 0 && message == show_existing_msg_) {
    RestoreWindow();
    return 0;
  }

  if (taskbar_created_msg_ != 0 && message == taskbar_created_msg_) {
    tray_added_ = false;
    InitTrayIcon();
    return 0;
  }

  switch (message) {
    case WM_CLOSE:
      if (!allow_exit_) {
        HideToTray();
        return 0;
      }
      ForceQuitNow();
      return 0;

    case kTrayCallbackMsg:
      if (lparam == WM_LBUTTONUP || lparam == WM_LBUTTONDBLCLK) {
        RestoreWindow();
      } else if (lparam == WM_RBUTTONUP || lparam == WM_CONTEXTMENU) {
        ShowTrayContextMenu();
      }
      return 0;

    case WM_COMMAND:
      if (LOWORD(wparam) == kMenuOpenId) {
        RestoreWindow();
        return 0;
      } else if (LOWORD(wparam) == kMenuQuitId) {
        RequestFullQuit();
        return 0;
      }
      break;

    case WM_TIMER:
      if (wparam == kForceQuitTimerId) {
        ForceQuitNow();
        return 0;
      }
      break;

    case WM_FONTCHANGE:
      flutter_controller_->engine()->ReloadSystemFonts();
      break;
  }

  return Win32Window::MessageHandler(hwnd, message, wparam, lparam);
}
