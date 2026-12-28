import 'package:flutter/foundation.dart';

bool _coreLicensesRegistered = false;

/// Registers third-party Rust (`orcsync-core`) open-source license attributions
/// with Flutter's [LicenseRegistry] so `showLicensePage` displays both Flutter
/// and native Rust core dependencies.
void registerOrcsyncCoreLicenses() {
  if (_coreLicensesRegistered) return;
  _coreLicensesRegistered = true;

  LicenseRegistry.addLicense(() async* {
    for (final entry in _rustCoreNotices) {
      yield LicenseEntryWithLineBreaks(
        <String>[entry.crate],
        '${entry.crate} — ${entry.license}\n\n${entry.notice}',
      );
    }
  });
}

class _RustCrateNotice {
  final String crate;
  final String license;
  final String notice;

  const _RustCrateNotice(this.crate, this.license, this.notice);
}

const List<_RustCrateNotice> _rustCoreNotices = <_RustCrateNotice>[
  _RustCrateNotice(
    'rustls / tokio-rustls / rustls-pemfile / rustls-pki-types (Rust core)',
    'Apache-2.0 OR ISC OR MIT',
    'Copyright (c) 2016 Joseph Birr-Pixton and rustls contributors.\n'
        'Licensed under the Apache License, Version 2.0, the ISC License, or the MIT License.',
  ),
  _RustCrateNotice(
    'ring (Rust core)',
    'ISC-style & OpenSSL/BoringSSL',
    'Copyright (c) 2015-2025 Brian Smith and contributors.\n'
        'Portions derived from BoringSSL / OpenSSL; licensed under the ISC-style license in ring.',
  ),
  _RustCrateNotice(
    'blake3 (Rust core)',
    'CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception',
    'Copyright (c) Jack O\'Connor and BLAKE3 contributors.\n'
        'Dual-licensed under CC0-1.0 and Apache-2.0.',
  ),
  _RustCrateNotice(
    'rcgen (Rust core)',
    'MIT OR Apache-2.0',
    'Copyright (c) est31 and rcgen contributors.\n'
        'Dual-licensed under MIT and Apache-2.0.',
  ),
  _RustCrateNotice(
    'tokio / bytes / tracing / tracing-subscriber (Rust core)',
    'MIT',
    'Copyright (c) Tokio Contributors.\n'
        'Licensed under the MIT License.',
  ),
  _RustCrateNotice(
    'sqlx & bundled SQLite (Rust core)',
    'MIT OR Apache-2.0 (SQLite: Public Domain)',
    'Copyright (c) LaunchBadge LLC and SQLx contributors.\n'
        'Dual-licensed under MIT and Apache-2.0. SQLite is dedicated to the public domain.',
  ),
  _RustCrateNotice(
    'serde / serde_json / thiserror / async-trait (Rust core)',
    'MIT OR Apache-2.0',
    'Copyright (c) David Tolnay, Erick Tryzelaar, and contributors.\n'
        'Dual-licensed under MIT and Apache-2.0.',
  ),
  _RustCrateNotice(
    'chrono / chrono-tz (Rust core)',
    'MIT OR Apache-2.0',
    'Copyright (c) Kang Seonghoon and Chrono contributors.\n'
        'Dual-licensed under MIT and Apache-2.0.',
  ),
  _RustCrateNotice(
    'notify (Rust core desktop watchers)',
    'CC0-1.0',
    'Copyright (c) Félix Saparelli, Daniel Faust, and notify contributors.\n'
        'Dedicated to the public domain under CC0-1.0.',
  ),
  _RustCrateNotice(
    'base64 / hex / rand / socket2 / unicode-normalization / uuid / libc / windows-sys (Rust core)',
    'MIT OR Apache-2.0',
    'Copyright (c) their respective authors and Rust ecosystem contributors.\n'
        'Dual-licensed under the MIT License and Apache License, Version 2.0.',
  ),
];
