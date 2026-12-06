#ifndef RUNNER_FLUTTER_WINDOW_H_
#define RUNNER_FLUTTER_WINDOW_H_

#include <flutter/dart_project.h>
#include <flutter/encodable_value.h>
#include <flutter/flutter_view_controller.h>
#include <flutter/method_channel.h>
#include <flutter/standard_method_codec.h>
#include <shellapi.h>

#include <memory>

#include "win32_window.h"

// A window that hosts a Flutter view and a Windows system tray icon so closing
// the window minimizes to the tray while background sync continues running.
class FlutterWindow : public Win32Window {
 public:
  // Creates a new FlutterWindow hosting a Flutter view running |project|.
  explicit FlutterWindow(const flutter::DartProject& project);
  virtual ~FlutterWindow();

 protected:
  // Win32Window:
  bool OnCreate() override;
  void OnDestroy() override;
  LRESULT MessageHandler(HWND window, UINT const message, WPARAM const wparam,
                         LPARAM const lparam) noexcept override;

 private:
  static constexpr UINT kTrayIconId = 1;
  static constexpr UINT kTrayCallbackMsg = WM_APP + 101;
  static constexpr UINT kMenuOpenId = 1001;
  static constexpr UINT kMenuQuitId = 1002;
  static constexpr UINT_PTR kForceQuitTimerId = 1003;

  void InitTrayIcon();
  void RemoveTrayIcon();
  void ShowTrayContextMenu();
  void RestoreWindow();
  void HideToTray();
  void RequestFullQuit();
  void ForceQuitNow();

  // The project to run.
  flutter::DartProject project_;

  // The Flutter instance hosted by this window.
  std::unique_ptr<flutter::FlutterViewController> flutter_controller_;
  std::unique_ptr<flutter::MethodChannel<flutter::EncodableValue>> tray_channel_;

  NOTIFYICONDATAW tray_nid_{};
  bool tray_added_ = false;
  bool allow_exit_ = false;
  bool minimize_notice_shown_ = false;
  UINT taskbar_created_msg_ = 0;
  UINT show_existing_msg_ = 0;
};

#endif  // RUNNER_FLUTTER_WINDOW_H_
