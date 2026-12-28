// ignore_for_file: deprecated_member_use

// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get appTitle => 'ORCSync';

  @override
  String get commonCancel => 'Cancel';

  @override
  String get commonSave => 'Save';

  @override
  String get commonApply => 'Apply';

  @override
  String get commonDelete => 'Delete';

  @override
  String get commonRemove => 'Remove';

  @override
  String get commonDiscard => 'Discard';

  @override
  String get commonRetry => 'Retry';

  @override
  String get commonRefresh => 'Refresh';

  @override
  String get commonDismiss => 'Dismiss';

  @override
  String get commonDetails => 'Details';

  @override
  String get commonReview => 'Review';

  @override
  String get commonDecline => 'Decline';

  @override
  String get commonTrust => 'Trust';

  @override
  String get commonPair => 'Pair';

  @override
  String get commonAdd => 'Add';

  @override
  String get commonChoose => 'Choose';

  @override
  String get commonChange => 'Change';

  @override
  String get commonBrowse => 'Browse';

  @override
  String get commonPaste => 'Paste';

  @override
  String get commonEdit => 'Edit';

  @override
  String get commonRename => 'Rename';

  @override
  String get commonReset => 'Reset';

  @override
  String get commonEnd => 'End';

  @override
  String get commonAllow => 'Allow';

  @override
  String get commonNotNow => 'Not now';

  @override
  String get commonOpenFolder => 'Open Folder';

  @override
  String get commonOpenFolderTooltip => 'Open folder';

  @override
  String get commonSyncNow => 'Sync Now';

  @override
  String get commonSyncing => 'Syncing…';

  @override
  String get commonPause => 'Pause';

  @override
  String get commonResume => 'Resume';

  @override
  String get commonScan => 'Scan';

  @override
  String get commonScanning => 'Scanning…';

  @override
  String get commonLoading => 'Loading…';

  @override
  String get commonHide => 'Hide';

  @override
  String get commonFull => 'Full';

  @override
  String get commonUnlimited => 'Unlimited';

  @override
  String get commonCustomEllipsis => 'Custom…';

  @override
  String get commonAllFiles => 'All files';

  @override
  String get commonOneTime => 'One-Time';

  @override
  String get commonReceiving => 'Receiving';

  @override
  String get commonSending => 'Sending';

  @override
  String get commonReceived => 'Received';

  @override
  String get commonSent => 'Sent';

  @override
  String get commonIncoming => 'Incoming';

  @override
  String get commonOutgoing => 'Outgoing';

  @override
  String get commonSystem => 'System';

  @override
  String get commonThisDevice => 'This Device';

  @override
  String get commonOtherDevice => 'the other device';

  @override
  String get commonUnnamedDevice => 'Unnamed Device';

  @override
  String get commonOrcsyncDevice => 'ORCSync Device';

  @override
  String get commonFolder => 'Folder';

  @override
  String get commonLocalFolder => 'Local folder';

  @override
  String get commonAndroidFolder => 'Android folder';

  @override
  String get commonDefaultFolder => 'Default folder';

  @override
  String get commonSavedFolder => 'Saved Folder';

  @override
  String get commonSavedSync => 'Saved Sync';

  @override
  String get commonSync => 'Sync';

  @override
  String get commonLogs => 'Logs';

  @override
  String get commonViewLogs => 'View Logs';

  @override
  String get commonSettings => 'Settings';

  @override
  String get commonDirectLink => 'Direct Link';

  @override
  String get commonRestoreDefaults => 'Restore Defaults';

  @override
  String get commonMoreOptions => 'More options';

  @override
  String commonCouldNotOpenFolder(String path) {
    return 'Could not open folder ($path)';
  }

  @override
  String commonCouldNotOpenNamedFolder(String name, String path) {
    return 'Could not open \"$name\" ($path)';
  }

  @override
  String commonFileCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '1 file',
    );
    return '$_temp0';
  }

  @override
  String commonDeviceCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count devices',
      one: '1 device',
    );
    return '$_temp0';
  }

  @override
  String commonSyncRuleCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count sync rules',
      one: '1 sync rule',
    );
    return '$_temp0';
  }

  @override
  String get statusOnline => 'Online';

  @override
  String get statusOffline => 'Offline';

  @override
  String get statusChecking => 'Checking…';

  @override
  String get statusRevoked => 'Revoked';

  @override
  String get statusWifi => 'Wi-Fi';

  @override
  String get statusActive => 'Active';

  @override
  String get statusExpired => 'Expired';

  @override
  String get statusPendingApproval => 'Pending Approval';

  @override
  String get statusPaused => 'Paused';

  @override
  String get statusDeclined => 'Declined';

  @override
  String get statusStopped => 'Stopped';

  @override
  String get statusCompleted => 'Completed';

  @override
  String get statusUnknown => 'Unknown';

  @override
  String get statusInSync => 'In Sync';

  @override
  String get statusCheckingFiles => 'Checking Files';

  @override
  String get statusOutOfSync => 'Out of Sync';

  @override
  String get statusMovingFiles => 'Moving Files';

  @override
  String get statusFilesMissing => 'Files Missing';

  @override
  String get statusMoveCancelled => 'Move Cancelled';

  @override
  String get statusMoveFailed => 'Move Failed';

  @override
  String get timeNeverSynced => 'Never synced';

  @override
  String get timeJustNow => 'Just now';

  @override
  String timeMinutesAgo(int count) {
    return '${count}m ago';
  }

  @override
  String timeHoursAgo(int count) {
    return '${count}h ago';
  }

  @override
  String timeDaysAgo(int count) {
    return '${count}d ago';
  }

  @override
  String get timeEarlier => 'Earlier';

  @override
  String get timeToday => 'Today';

  @override
  String get timeYesterday => 'Yesterday';

  @override
  String get homeTabDevices => 'Devices';

  @override
  String get homeTabFeed => 'Feed';

  @override
  String get homeTabFolders => 'Folders';

  @override
  String get homeTitleDevices => 'Devices';

  @override
  String get homeTitleSync => 'ORCSync';

  @override
  String get homeTitleFolders => 'Folders';

  @override
  String get homeStarting => 'Starting ORCSync…';

  @override
  String get homePairDevice => 'Pair Device';

  @override
  String get homeNewSync => 'Send';

  @override
  String homeDirectLinkBanner(String detail) {
    return 'Direct Link active • $detail';
  }

  @override
  String get homeStartupFolderTitle => 'Choose Save Folder';

  @override
  String get homeStartupFolderBody =>
      'Choose where to save received files (for example, Download/ORCSync) so incoming syncs work right away.';

  @override
  String get homeStartupFolderGrant => 'Grant Access';

  @override
  String homeStartupFolderSaved(String path) {
    return 'Default save folder set to $path';
  }

  @override
  String errorPeerUnavailableTitle(String peer) {
    return 'Can\'t reach $peer';
  }

  @override
  String get errorPeerUnavailableDetail =>
      'Check that both devices are on the same Wi-Fi network.';

  @override
  String get errorRemotePermissionTitle => 'Destination permission denied';

  @override
  String errorRemotePermissionDetail(String peer, String message) {
    return 'ORCSync on $peer could not write to its destination folder ($message).';
  }

  @override
  String get errorFolderAccessTitle => 'Folder access needed';

  @override
  String errorFolderAccessDetail(String folder) {
    return 'ORCSync no longer has permission to read $folder.';
  }

  @override
  String get errorRegrantAccess => 'Re-grant Access';

  @override
  String get errorRemoteUnavailableTitle => 'Destination unavailable';

  @override
  String errorRemoteUnavailableDetail(String peer) {
    return 'The destination folder on $peer is not available right now.';
  }

  @override
  String get errorFolderUnavailableTitle => 'Folder unavailable';

  @override
  String errorFolderUnavailableDetail(String folder) {
    return '$folder is not available right now.';
  }

  @override
  String get errorStorageFullTitle => 'Storage full';

  @override
  String get errorStorageFullDetail =>
      'Not enough storage space to continue syncing.';

  @override
  String get errorCheckStorage => 'Check Storage';

  @override
  String get errorOutOfDateTitle => 'Sync rule out of date';

  @override
  String errorOutOfDateDetail(String peer) {
    return 'This sync no longer matches $peer\'s settings.';
  }

  @override
  String get errorIntegrityTitle => 'Verification failed';

  @override
  String get errorIntegrityDetail =>
      'A file failed verification and was not saved.';

  @override
  String get errorUnsupportedTitle => 'Option not supported';

  @override
  String errorUnsupportedDetail(String peer) {
    return '$peer doesn\'t support one of the options in this sync.';
  }

  @override
  String get errorAdjustOptions => 'Adjust Options';

  @override
  String get errorRevokedTitle => 'Sync stopped';

  @override
  String errorRevokedDetail(String peer) {
    return 'This sync was permanently stopped on $peer.';
  }

  @override
  String get errorValidationTitle => 'Invalid input';

  @override
  String get errorGenericTitle => 'Something went wrong';

  @override
  String get errorActionFailedTitle => 'Action failed';

  @override
  String get errorDeviceUnreachable => 'Device unreachable';

  @override
  String get securityCodeLabel => 'Security Code';

  @override
  String get securityCodeTapFull => 'Tap to show full security code';

  @override
  String get securityCodeCopyFull => 'Copy full security code';

  @override
  String get securityCodeCopied => 'Security code copied';

  @override
  String get sizeLimitCustomTitle => 'Custom max file size';

  @override
  String sizeLimitInputLabel(String unit) {
    return 'Size ($unit)';
  }

  @override
  String get sizeLimitHintGb => 'e.g. 25';

  @override
  String get sizeLimitHintMb => 'e.g. 750';

  @override
  String sizeLimitCustomSelected(String size) {
    return 'Custom ($size)';
  }

  @override
  String get sizeLimitNoLimit => 'No size limit';

  @override
  String sizeLimitMax(String size) {
    return 'Max $size';
  }

  @override
  String get collisionSectionTitle => 'Same-Name File Updates';

  @override
  String get collisionSectionSubtitle =>
      'Choose how updated files with the same name are saved here.';

  @override
  String get collisionReplaceTitle => 'Replace existing file';

  @override
  String get collisionReplaceSubtitle =>
      'Default • Updates the synced copy. Locally edited files stay untouched.';

  @override
  String get collisionRenameTitle => 'Keep latest & timestamp previous';

  @override
  String get collisionRenameSubtitle =>
      'Latest keeps the original name; the previous copy gets a date added.';

  @override
  String get collisionAddTitle => 'Keep both (timestamp new)';

  @override
  String get collisionAddSubtitle =>
      'Existing file stays untouched; the new copy gets a date added.';

  @override
  String collisionPreviewAdd(String filename, String stamped) {
    return 'Existing: $filename  •  New saved as: $stamped';
  }

  @override
  String collisionPreviewRename(String filename, String stamped) {
    return 'Latest: $filename  •  Previous moved to: $stamped';
  }

  @override
  String collisionPreviewReplace(String filename) {
    return 'Latest overwrites synced copy at: $filename';
  }

  @override
  String get cycleLoopBlockedTitle => 'Sync loop prevented';

  @override
  String cycleLoopSendingBody(String syncLabel, String peer) {
    return 'This folder already receives \"$syncLabel\" from $peer. Sharing it back would create a loop — pick a different folder.';
  }

  @override
  String cycleLoopReceivingBody(String syncLabel, String peer) {
    return 'This folder already sends \"$syncLabel\" to $peer. Saving files here would create a loop — pick a different folder.';
  }

  @override
  String get cycleRelayTitle => 'Forwarding to another device';

  @override
  String cycleRelayBody(String syncLabel, String peer) {
    return 'This folder already receives \"$syncLabel\" from $peer. Sharing it to another device is fine — ORCSync prevents loops automatically.';
  }

  @override
  String get cycleAnotherSync => 'another sync';

  @override
  String get cycleAnotherDevice => 'another device';

  @override
  String get presetKeepFoldersName => 'Keep Folders';

  @override
  String get presetKeepFoldersSub => 'Original folders';

  @override
  String get presetByDateName => 'By Date';

  @override
  String get presetByDateSub => 'Year / Month';

  @override
  String get presetTypeDateName => 'Type & Date';

  @override
  String get presetTypeDateSub => 'PHOTO / 2026-11';

  @override
  String get presetSenderDateName => 'By Sender & Date';

  @override
  String get presetSenderDateSub => 'Device / Month';

  @override
  String get incomingSaveDestination => 'Save destination';

  @override
  String get incomingChooseFolder => 'Choose Folder';

  @override
  String get incomingAndroidPickHint =>
      'Pick a folder on this device (such as Download/ORCSync) so saved files stay visible in your file manager.';

  @override
  String get incomingAppPrivateNotice =>
      'Saved in app-private storage (hidden from file managers).';

  @override
  String get incomingMoveToShared => 'Move to Shared Folder';

  @override
  String get incomingSetDefault => 'Use as default folder for new syncs';

  @override
  String get incomingSelectFolderHint => 'Choose a folder…';

  @override
  String get incomingOtherFolder => 'Other folder…';

  @override
  String get incomingOrganizeFiles => 'Organize files';

  @override
  String get incomingCustomLayout => 'Custom layout';

  @override
  String get incomingCustomize => 'Customize…';

  @override
  String get incomingCustomActiveHint =>
      'Using custom layout. Tap a preset below to switch.';

  @override
  String get incomingTemplateIssue => 'Folder pattern issue';

  @override
  String get incomingExampleFile => 'Example saved file';

  @override
  String get incomingPrivacyNote =>
      'Your save folder and layout stay private on this device.';

  @override
  String get incomingUnlimitedSize => 'Unlimited file size';

  @override
  String get incomingSharingPreview => 'Sharing layout preview';

  @override
  String get incomingLayoutPrivate => 'Layout private';

  @override
  String get incomingMaxAcceptedSize => 'Max file size';

  @override
  String get incomingSharePreviewTitle =>
      'Share folder layout preview with sender';

  @override
  String get incomingSharePreviewSubtitle => 'Off by default.';

  @override
  String get transferSending => 'Sending';

  @override
  String get transferReceiving => 'Receiving';

  @override
  String transferHeader(
    String direction,
    int current,
    int total,
    String bytes,
  ) {
    return '$direction • $current / $total files • $bytes';
  }

  @override
  String transferVerifyingFile(String fileName) {
    return 'Verifying $fileName…';
  }

  @override
  String transferLiveCounterReceiving(int done, int total) {
    return 'Receiving $done of $total files';
  }

  @override
  String transferLiveCounterSending(int done, int total) {
    return 'Sending $done of $total files';
  }

  @override
  String get transferReceivingEllipsis => 'Receiving files…';

  @override
  String get transferSendingEllipsis => 'Sending files…';

  @override
  String get transferringEllipsis => 'Transferring…';

  @override
  String migrationMovingBanner(
    String name,
    int moved,
    int total,
    String missingPart,
  ) {
    return 'Moving saved files for \"$name\" • $moved / $total moved$missingPart';
  }

  @override
  String migrationMissingSuffix(int count) {
    return ' • $count not found locally';
  }

  @override
  String migrationCheckingBanner(String name) {
    return 'Checking saved files for \"$name\"…';
  }

  @override
  String migrationPartialMissingBanner(String name, int moved, int missing) {
    return 'Couldn\'t find all files for \"$name\" — $moved moved, $missing not found locally';
  }

  @override
  String migrationFailedBanner(String name) {
    return 'Could not finish moving saved files for \"$name\"';
  }

  @override
  String migrationOutOfSyncBanner(String name) {
    return 'Folder is out of sync for \"$name\" — saved files need moving';
  }

  @override
  String get migrationReorganize => 'Reorganize';

  @override
  String get migrationCardTitle => 'Saved Files';

  @override
  String migrationMovingProgress(int moved, int total) {
    return 'Moving saved files • $moved / $total moved';
  }

  @override
  String get migrationChecking => 'Checking saved files…';

  @override
  String migrationMovingFile(String fileName) {
    return 'Moving $fileName…';
  }

  @override
  String migrationAllInPlace(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'All $count saved files are in place.',
      one: 'All 1 saved file is in place.',
    );
    return '$_temp0';
  }

  @override
  String migrationMissingSummary(int moved, int missing) {
    return 'Moved $moved, $missing not found on this device.';
  }

  @override
  String migrationMetricInPlace(int count) {
    return 'In place: $count';
  }

  @override
  String migrationMetricMoved(int count) {
    return 'Moved: $count';
  }

  @override
  String migrationMetricRenamed(int count) {
    return 'Renamed to avoid overwrite: $count';
  }

  @override
  String migrationMetricMissing(int count) {
    return 'Not found locally: $count';
  }

  @override
  String migrationMetricSkipped(int count) {
    return 'Skipped (missing date): $count';
  }

  @override
  String migrationConflictNote(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count files were renamed with a unique suffix to avoid overwriting existing files.',
      one: '1 file was renamed with a unique suffix to avoid overwriting existing files.',
    );
    return '$_temp0';
  }

  @override
  String get migrationIdleHint =>
      'Check that saved files match your current folder and layout.';

  @override
  String get migrationCancelMove => 'Cancel Move';

  @override
  String get migrationCheckReorganize => 'Check & Reorganize';

  @override
  String migrationRefreshingFrom(String peer) {
    return 'Refreshing from $peer…';
  }

  @override
  String migrationRequestRefreshFrom(String peer) {
    return 'Request Refresh from $peer';
  }

  @override
  String get migrationAcknowledgeDismiss => 'Acknowledge & Dismiss';

  @override
  String get migrationRefreshUnavailable =>
      'Refresh isn\'t available for \'New files only\' syncs.';

  @override
  String migrationRefreshQueued(String peer, int count) {
    return 'Queued for $peer ($count missing) — starts when it reconnects.';
  }

  @override
  String migrationRefreshInProgress(String peer, int restored, int total) {
    return 'Refreshing from $peer • $restored / $total restored…';
  }

  @override
  String migrationRefreshDone(int count, String peer) {
    return 'Restored all $count missing files from $peer.';
  }

  @override
  String migrationRefreshPartial(
    int restored,
    int total,
    int unavailable,
    String peer,
  ) {
    return 'Restored $restored of $total missing files • $unavailable changed or removed on $peer.';
  }

  @override
  String get migrationRefreshCancelled => 'Refresh cancelled.';

  @override
  String get migrationRefreshFailed => 'Refresh failed.';

  @override
  String get feedPillOneTime => 'One-Time Transfer';

  @override
  String get feedPillShareRequest => 'Share Request';

  @override
  String get feedPillMissingFiles => 'Missing Files';

  @override
  String get feedPillReceiveError => 'Receive Error';

  @override
  String get feedPillSendError => 'Send Error';

  @override
  String get feedReviewAccept => 'Review & Accept';

  @override
  String get feedRetryNow => 'Retry Now';

  @override
  String get feedAcknowledge => 'Acknowledge';

  @override
  String get feedRefreshFromSender => 'Refresh from Sender';

  @override
  String feedMoreFiles(String files, int extra) {
    return '$files + $extra more';
  }

  @override
  String get iconLabelFolders => 'Folders';

  @override
  String get iconLabelCalendar => 'Calendar';

  @override
  String get iconLabelMedia => 'Media';

  @override
  String get iconLabelPeople => 'People';

  @override
  String get iconLabelCamera => 'Camera';

  @override
  String get iconLabelVideo => 'Video';

  @override
  String get iconLabelAudio => 'Audio';

  @override
  String get iconLabelDocuments => 'Documents';

  @override
  String get iconLabelStorage => 'Storage';

  @override
  String get iconLabelFavorite => 'Favorite';

  @override
  String get iconLabelHome => 'Home';

  @override
  String get iconLabelWork => 'Work';

  @override
  String get iconLabelFamily => 'Family';

  @override
  String get iconLabelDrive => 'Drive';

  @override
  String get tokenTipCategory => 'File type';

  @override
  String get tokenTipYear => 'Year';

  @override
  String get tokenTipMonth => 'Month';

  @override
  String get tokenTipDay => 'Day';

  @override
  String get tokenTipYearMonth => 'Year-Month';

  @override
  String get tokenTipRelDir => 'Original folder';

  @override
  String get tokenTipFilename => 'Full filename';

  @override
  String get tokenTipStem => 'Name without extension';

  @override
  String get tokenTipExt => 'File extension';

  @override
  String get tokenTipPeerName => 'Sender device';

  @override
  String get tokenTipPeerId => 'Sender device ID';

  @override
  String get tokenTipSyncName => 'Sync name';

  @override
  String get tokenTipSyncId => 'Sync ID';

  @override
  String get tokenTipDigest => 'Short unique ID';

  @override
  String devicesConnectedDirectly(String peer) {
    return 'Connected directly to $peer';
  }

  @override
  String devicesDeleteAllTitle(String peer) {
    return 'Delete $peer and all syncs?';
  }

  @override
  String devicesRemoveTitle(String peer) {
    return 'Remove $peer?';
  }

  @override
  String devicesDeleteAllBody(String peer, int incoming, int sending) {
    return 'Delete $peer and its syncs ($incoming incoming, $sending sending)?\n\nSaved files are never deleted, and you can pair again later.';
  }

  @override
  String get devicesRemoveRevokedBody =>
      'Remove this device from your list? Saved files are never deleted, and you can pair again later.';

  @override
  String get devicesDeleteAllConfirm => 'Delete Device & Syncs';

  @override
  String get devicesRemoveConfirm => 'Remove Device';

  @override
  String devicesDeletedSnack(String peer) {
    return 'Deleted $peer and all its syncs';
  }

  @override
  String devicesRemovedSnack(String peer) {
    return 'Removed $peer';
  }

  @override
  String get devicesNoneNearby =>
      'No nearby ORCSync devices found on this network';

  @override
  String devicesFoundNearby(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Found $count nearby devices — checking connection…',
      one: 'Found 1 nearby device — checking connection…',
    );
    return '$_temp0';
  }

  @override
  String get devicesAppPrivateSnack =>
      'Files are in app-private storage. Open this sync to move them to a shared folder.';

  @override
  String devicesSyncUpToDate(String name) {
    return '\"$name\" is up to date';
  }

  @override
  String devicesSyncedFiles(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Synced $count files for \"$name\"',
      one: 'Synced 1 file for \"$name\"',
    );
    return '$_temp0';
  }

  @override
  String get devicesTrustRemoved => 'Trust removed';

  @override
  String get devicesNoSyncRulesYet => 'No sync rules yet';

  @override
  String devicesReceivingCount(int count) {
    return '$count receiving';
  }

  @override
  String devicesSendingCount(int count) {
    return '$count sending';
  }

  @override
  String get devicesEmptyTitle => 'No paired devices yet';

  @override
  String get devicesEmptySubtitle =>
      'Pair another phone or computer on your network to share folders.';

  @override
  String get devicesFindOnNetwork => 'Find on Network';

  @override
  String devicesWantsToPair(String peer) {
    return '$peer wants to pair';
  }

  @override
  String devicesPairCode(String code) {
    return 'Code: $code';
  }

  @override
  String get devicesSectionTrusted => 'TRUSTED DEVICES';

  @override
  String get devicesSectionNearby => 'NEARBY DEVICES';

  @override
  String get devicesConnectDirect => 'Connect Direct';

  @override
  String get devicesTrustRevokedNoRules => 'Trust revoked — syncing stopped.';

  @override
  String devicesNoActiveRulesWith(String peer) {
    return 'No active syncs with $peer yet.';
  }

  @override
  String get devicesDeviceInfo => 'Device Info';

  @override
  String get devicesSendFiles => 'Send Files';

  @override
  String get devicesShareFolder => 'Share Folder';

  @override
  String get devicesWaitingApproval => 'Waiting for approval';

  @override
  String devicesPausedFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Paused • $count files',
      one: 'Paused • 1 file',
    );
    return '$_temp0';
  }

  @override
  String devicesFailedReceived(int failed, int committed) {
    return '$failed failed • $committed received';
  }

  @override
  String devicesFailedSent(int failed, int committed) {
    return '$failed failed • $committed sent';
  }

  @override
  String devicesFilesReceived(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files received',
      one: '1 file received',
    );
    return '$_temp0';
  }

  @override
  String devicesFilesSent(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files sent',
      one: '1 file sent',
    );
    return '$_temp0';
  }

  @override
  String devicesSwitchPause(String name) {
    return 'Pause $name';
  }

  @override
  String devicesSwitchResume(String name) {
    return 'Resume $name';
  }

  @override
  String get deviceDetailTitle => 'Device';

  @override
  String get deviceDetailNotFound => 'Device not found';

  @override
  String get deviceDetailNotFoundSub => 'This device may have been removed.';

  @override
  String get deviceDetailEditAliasTitle => 'Edit Device Name';

  @override
  String deviceDetailEditAliasBody(String name) {
    return 'Set a local nickname for \"$name\" on this device (leave blank to reset).';
  }

  @override
  String get deviceDetailAliasLabel => 'Nickname';

  @override
  String deviceDetailAliasUpdated(String name) {
    return 'Renamed to \"$name\"';
  }

  @override
  String deviceDetailAliasCleared(String name) {
    return 'Nickname cleared — using \"$name\"';
  }

  @override
  String get deviceDetailReorgTitle => 'Reorganize Saved Files?';

  @override
  String deviceDetailReorgBody(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count receiving syncs use this device\'s name in their folder layout.',
      one: '1 receiving sync uses this device\'s name in its folder layout.',
    );
    return '$_temp0\n\nApply to future files only, or move existing saved files too?';
  }

  @override
  String get deviceDetailFutureOnly => 'Future Files Only';

  @override
  String get deviceDetailReorgConfirm => 'Reorganize Saved Files';

  @override
  String deviceDetailReorgPartial(int started, int failed) {
    return 'Checking $started syncs ($failed failed to start)';
  }

  @override
  String get deviceDetailReorgFailed =>
      'Could not start reorganizing saved files';

  @override
  String get deviceDetailReorgStarted =>
      'Checking saved files for the new name…';

  @override
  String get deviceDetailAddressTitle => 'Manual Network Address';

  @override
  String get deviceDetailAddressLabel => 'Address (IP:Port)';

  @override
  String deviceDetailAddressUpdated(String peer) {
    return 'Updated address for $peer';
  }

  @override
  String deviceDetailRevokeTitle(String peer) {
    return 'Revoke trust for $peer?';
  }

  @override
  String get deviceDetailRevokeBody =>
      'Syncing stops until you pair again. Saved files are never deleted.';

  @override
  String get deviceDetailRevokeButton => 'Revoke Trust';

  @override
  String deviceDetailRevokedSnack(String peer) {
    return 'Revoked trust for $peer';
  }

  @override
  String get deviceDetailConnectedDirect => 'Connected via Direct Link';

  @override
  String get deviceDetailConnectedWifi => 'Connected via Wi-Fi';

  @override
  String get deviceDetailCheckingConn => 'Checking connection…';

  @override
  String get deviceDetailOfflineStatus => 'Not reachable right now';

  @override
  String get deviceDetailRevokedStatus => 'Revoked • Connections blocked';

  @override
  String get deviceDetailSectionIdentity => 'Identity';

  @override
  String deviceDetailOriginalName(String name) {
    return 'Device name: $name';
  }

  @override
  String get deviceDetailEditNickname => 'Edit Nickname';

  @override
  String get deviceDetailSetNickname => 'Set Nickname';

  @override
  String get deviceDetailClearNickname => 'Clear Nickname';

  @override
  String deviceDetailPairedAt(String date) {
    return 'Paired: $date';
  }

  @override
  String get deviceDetailSectionConnectivity => 'Connection';

  @override
  String get deviceDetailNoAddress => 'No address saved';

  @override
  String deviceDetailFreeStorage(String size) {
    return '$size free storage';
  }

  @override
  String deviceDetailFirewallWarn(String endpoint, String peer) {
    return 'Found on Wi-Fi ($endpoint), but couldn\'t connect. Check firewall settings on $peer.';
  }

  @override
  String get deviceDetailLocalNetwork => 'local network';

  @override
  String get deviceDetailCheckNow => 'Check Now';

  @override
  String get deviceDetailEditAddress => 'Manual Address';

  @override
  String get deviceDetailHostDirect => 'Host Direct Link';

  @override
  String get deviceDetailScanDirect => 'Scan Direct QR';

  @override
  String deviceDetailSectionFolders(String peer) {
    return 'Folders Synced with $peer';
  }

  @override
  String deviceDetailNoFolders(String peer) {
    return 'No synced folders with $peer yet.';
  }

  @override
  String deviceDetailSendOnceTo(String peer) {
    return 'Send Files Once to $peer';
  }

  @override
  String deviceDetailShareWith(String peer) {
    return 'Share Folder with $peer';
  }

  @override
  String get deviceDetailSectionTrust => 'Trust & Security';

  @override
  String get deviceDetailRevokedCardTitle => 'Revoked Device';

  @override
  String get deviceDetailRevokeCardTitle => 'Revoke Device Trust';

  @override
  String get deviceDetailRevokedCardBody =>
      'Remove this device and its syncs. Saved files are never deleted.';

  @override
  String get deviceDetailRevokeCardBody =>
      'Stops all syncs with this device. Saved files are never deleted.';

  @override
  String deviceDetailRuleSubtitle(String state, String files) {
    return '$state • $files';
  }

  @override
  String get pairTitle => 'Pair Device';

  @override
  String pairPairedWith(String peer) {
    return 'Paired with $peer!';
  }

  @override
  String pairDeclinedFrom(String peer) {
    return 'Declined pairing from $peer';
  }

  @override
  String get pairDirectAndroidOnly =>
      'Direct Link QR codes only work on Android.';

  @override
  String get pairOwnCodeError =>
      'That\'s this device\'s code. Scan or paste the other device\'s code.';

  @override
  String get pairInvalidCode => 'Not a valid invite code.';

  @override
  String pairConnectedDirect(String peer) {
    return 'Connected directly to $peer!';
  }

  @override
  String pairDirectWarning(String peer, String warning) {
    return 'Paired with $peer, but Direct Link failed: $warning';
  }

  @override
  String pairPairedAndDirect(String peer) {
    return 'Paired & connected directly to $peer!';
  }

  @override
  String pairPeerDeclined(String peer) {
    return '$peer declined pairing';
  }

  @override
  String get pairSessionExpired => 'Pairing code expired. Try again.';

  @override
  String get pairClipboardEmpty => 'Clipboard is empty';

  @override
  String get pairScannerUnavailable =>
      'Camera scanner unavailable. Paste the invite code below instead.';

  @override
  String pairConfirmCode(String peer) {
    return 'Check that this 6-digit code matches on $peer:';
  }

  @override
  String get pairScannedQrCode => 'Scanned your QR code. Security code:';

  @override
  String get pairCodesMatchTrust => 'Codes Match — Trust';

  @override
  String get pairTrustDevice => 'Trust Device';

  @override
  String get pairTabShowQr => 'Show My QR';

  @override
  String get pairTabAddDevice => 'Add Device';

  @override
  String get pairPreparingTitle => 'Preparing device code…';

  @override
  String get pairPreparingSub => 'Starting network service…';

  @override
  String get pairQrCaption => 'Scan on your other device, then tap Trust here';

  @override
  String get pairQrCaptionSimple => 'Scan or paste on your other device';

  @override
  String get pairMySecurityCode => 'My Security Code';

  @override
  String get pairInviteCopied => 'Invite code copied';

  @override
  String get pairCopyInvite => 'Copy Invite Code';

  @override
  String get pairRefreshQrTooltip => 'Refresh QR code';

  @override
  String get pairQrHelper =>
      'Once scanned, a Trust prompt appears at the top of this screen.';

  @override
  String pairSuccessBanner(String peer) {
    return 'Paired with $peer! You can start syncing right away.';
  }

  @override
  String pairVerifyWith(String peer) {
    return 'Verify Code with $peer';
  }

  @override
  String pairWaitingForTrust(String peer) {
    return 'Waiting for $peer to tap Trust…';
  }

  @override
  String get pairVerifyBothScreens => 'Make sure both screens show this code:';

  @override
  String get pairScanQrButton => 'Scan QR Code';

  @override
  String get pairNearbyTitle => 'Nearby on Wi-Fi';

  @override
  String get pairNoNearby =>
      'No nearby devices found on Wi-Fi. Tap Scan, or use a QR or invite code.';

  @override
  String get pairPasteSectionTitle => 'Paste Invite Code';

  @override
  String get pairPasteHint => 'Paste invite code here';

  @override
  String get pairVerifyIdentityTitle => 'Verify Device';

  @override
  String get pairNoAddress => 'No address';

  @override
  String pairCheckMatchesOn(String peer) {
    return 'Check this matches on $peer';
  }

  @override
  String get directLinkActiveSnack =>
      'Direct Link active — ready for another phone';

  @override
  String get directLinkEndedSnack => 'Direct Link ended';

  @override
  String directLinkPairedSnack(String peer) {
    return 'Paired with $peer over Direct Link!';
  }

  @override
  String directLinkConnectedSnack(String peer) {
    return 'Connected to $peer';
  }

  @override
  String get directLinkInvalidQr =>
      'Not a Direct Link QR code. Scan the QR under Host Direct Link on the other phone.';

  @override
  String directLinkSetupFailed(String peer, String warning) {
    return 'Paired with $peer, but Direct Link setup failed: $warning';
  }

  @override
  String get directLinkQrExpired =>
      'QR code expired. Refresh it on the other phone and try again.';

  @override
  String get directLinkTabHost => 'Host Direct Link';

  @override
  String get directLinkTabJoin => 'Join / Reconnect';

  @override
  String get directLinkIntroTitle => 'Sync phone-to-phone without Wi-Fi';

  @override
  String get directLinkIntroBody =>
      'Start a private phone-to-phone link. Paired phones reconnect in 1 tap; new phones scan the QR once.';

  @override
  String get directLinkStarting => 'Starting Direct Link…';

  @override
  String get directLinkStart => 'Start Direct Link';

  @override
  String directLinkConnectedPeer(String peer) {
    return 'Connected • $peer';
  }

  @override
  String directLinkConnectedCount(String devices) {
    return 'Connected • $devices';
  }

  @override
  String get directLinkWaiting => 'Direct Link active • Waiting for a phone…';

  @override
  String directLinkIdleNote(String ssid) {
    return '$ssid • Auto-ends after 10 min idle';
  }

  @override
  String get directLinkNewDeviceQr => 'New device? Scan this QR';

  @override
  String get directLinkPairedTapHint =>
      'Paired phones can tap Connect Direct without scanning.';

  @override
  String get directLinkRefreshQr => 'Refresh QR';

  @override
  String get directLinkEndButton => 'End Direct Link';

  @override
  String directLinkConnectedTo(String peer) {
    return 'Connected to $peer';
  }

  @override
  String get directLinkHostFallback => 'Host';

  @override
  String get directLinkReadyHint =>
      'You can now switch to Feed or Folders to sync files.';

  @override
  String get directLinkQuickReconnect => '1-Tap Direct Reconnect';

  @override
  String get directLinkReconnectHint =>
      'Start Host Direct Link on the other phone, then tap Connect Direct.';

  @override
  String get directLinkScanTitle => 'Scan Direct Link QR';

  @override
  String get directLinkOrJoinQr => 'Or join a new device via QR';

  @override
  String get directLinkScanBody =>
      'Scan the QR under Host Direct Link on the other phone to connect or pair.';

  @override
  String get directLinkScanButton => 'Scan Direct Link QR';

  @override
  String get directLinkHideManual => 'Hide Manual Entry';

  @override
  String get directLinkShowManual => 'Enter Code Manually';

  @override
  String get directLinkCodeLabel => 'Direct Link Code';

  @override
  String get directLinkCodeHint => 'Paste direct link code';

  @override
  String get directLinkJoinWithCode => 'Join with Code';

  @override
  String syncSyncedWithBytes(int count, String bytes) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Synced $count files ($bytes)',
      one: 'Synced 1 file ($bytes)',
    );
    return '$_temp0';
  }

  @override
  String syncSyncedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Synced $count files',
      one: 'Synced 1 file',
    );
    return '$_temp0';
  }

  @override
  String syncDeclinedSnack(String name) {
    return 'Declined \"$name\"';
  }

  @override
  String get syncMissingCleared => 'Missing files dismissed.';

  @override
  String get syncNoticeDismissed => 'Notice dismissed.';

  @override
  String syncRequestedMissing(String peer) {
    return 'Requested missing files from $peer';
  }

  @override
  String get syncFilterAll => 'All Activity';

  @override
  String syncFilterAttention(int count) {
    return 'Needs Attention ($count)';
  }

  @override
  String get syncTransferFallback => 'Sync Transfer';

  @override
  String syncWantsToShare(String peer, String name) {
    return '$peer wants to share \"$name\"';
  }

  @override
  String get syncMovingFilesSnack => 'Moving saved files to the new location…';

  @override
  String get syncLoadEarlier => 'Load earlier activity';

  @override
  String get syncEmptyAttentionTitle => 'Nothing needs attention';

  @override
  String get syncEmptyActivityTitle => 'No sync activity yet';

  @override
  String get syncEmptyAttentionSub => 'Everything is up to date.';

  @override
  String get syncEmptyNoPeersSub =>
      'Pair another device on your network first, then choose a folder to share.';

  @override
  String get syncEmptyNoRulesSub =>
      'Create a sync to start sharing files directly between your devices.';

  @override
  String get syncShowAllActivity => 'Show All Activity';

  @override
  String get syncPairADevice => 'Pair a Device';

  @override
  String get syncCreateFirst => 'Create Your First Sync';

  @override
  String foldersMovingSnack(String name, String path) {
    return 'Moving \"$name\" to $path…';
  }

  @override
  String get foldersAppPrivateTitle => 'Saved in App-Private Storage';

  @override
  String get foldersAppPrivateBody =>
      'File managers can\'t browse app-private storage. Move this sync to a shared folder (such as Download/ORCSync) to open your files directly.';

  @override
  String foldersUpToDateDevices(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Folder is up to date across $count devices',
      one: 'Folder is up to date on 1 device',
    );
    return '$_temp0';
  }

  @override
  String foldersSyncedDevices(String files, String devices) {
    return 'Synced $files across $devices';
  }

  @override
  String get foldersMixedFilters => 'Mixed file filters';

  @override
  String foldersFilterAll(int count) {
    return 'All ($count)';
  }

  @override
  String foldersFilterReceiving(int count) {
    return 'Receiving ($count)';
  }

  @override
  String foldersFilterSending(int count) {
    return 'Sending ($count)';
  }

  @override
  String get foldersEmptyTitle => 'No synced folders yet';

  @override
  String get foldersEmptySub =>
      'Share a folder or accept one from a paired device.';

  @override
  String foldersFailedSynced(int failed, int committed) {
    return '$failed failed • $committed synced';
  }

  @override
  String foldersFilesSynced(String files) {
    return '$files synced';
  }

  @override
  String foldersViewDevice(String peer) {
    return 'View $peer';
  }

  @override
  String get foldersAppPrivatePill => 'App-private storage';

  @override
  String foldersMissingLocalPill(int count) {
    return '$count files not found locally';
  }

  @override
  String get foldersOutOfSyncPill => 'Out of sync';

  @override
  String get wizardAddFolderTitle => 'Add Folder';

  @override
  String get wizardFolderLabel => 'Label';

  @override
  String get wizardDefaultFolderLabel => 'Photos';

  @override
  String get wizardFolderPath => 'Folder path';

  @override
  String get wizardAddFileTitle => 'Add File';

  @override
  String get wizardFilePath => 'File path';

  @override
  String wizardSentOneTime(String title, String peer) {
    return 'Sent \"$title\" to $peer';
  }

  @override
  String wizardSavedOneTimeOffline(String title, String peer, String detail) {
    return 'Saved transfer \"$title\", but $peer couldn\'t be reached ($detail)';
  }

  @override
  String wizardSentInvite(String title, String peer) {
    return 'Sent sync invite \"$title\" to $peer';
  }

  @override
  String wizardSavedSyncOffline(String title, String peer, String detail) {
    return 'Saved sync \"$title\", but $peer couldn\'t be reached ($detail)';
  }

  @override
  String get wizardTitleOneTime => 'Send Files Once';

  @override
  String get wizardTitleContinuous => 'New Sync';

  @override
  String get wizardModeContinuous => 'Send From';

  @override
  String get wizardModeOneTime => 'Send Once';

  @override
  String get wizardModeOneTimeHint => 'Send selected files once.';

  @override
  String get wizardModeContinuousHint =>
      'Continuously send new files from a folder.';

  @override
  String get wizardSectionDevice => 'Send to device';

  @override
  String get wizardNoPeersSub => 'Pair a device first.';

  @override
  String get wizardSectionFiles => 'Files to send';

  @override
  String get wizardChooseFiles => 'Choose Files';

  @override
  String get wizardAddMore => 'Add More';

  @override
  String get wizardNoFilesTitle => 'No files selected yet';

  @override
  String get wizardNoFilesSub => 'Pick files from this device to send.';

  @override
  String get wizardRemoveFile => 'Remove file';

  @override
  String wizardFilesSelected(String files) {
    return '$files selected';
  }

  @override
  String get wizardSectionTransferName => 'Transfer name (optional)';

  @override
  String get wizardTransferNameLabel => 'Transfer name';

  @override
  String get wizardTransferNameHint => 'e.g. Demo Slides';

  @override
  String get wizardSectionFolder => 'Send from folder';

  @override
  String get wizardPickFolder => 'Pick Folder';

  @override
  String get wizardNoFoldersTitle => 'No folders added yet';

  @override
  String get wizardNoFoldersSub => 'Pick a folder from this device to share.';

  @override
  String get wizardSectionSyncName => 'Sync name';

  @override
  String get wizardSyncNameHint => 'e.g. Camera Roll';

  @override
  String get wizardSectionWhichFiles => 'Which files';

  @override
  String get wizardCustomExtLabel => 'Custom file extensions (optional)';

  @override
  String get wizardCustomExtHint =>
      'Leave empty for all files, or e.g. jpg, png, mp4';

  @override
  String get wizardSectionStartingPoint => 'Starting point';

  @override
  String get wizardIncludeExisting => 'Existing & new';

  @override
  String get wizardNewOnly => 'New files only';

  @override
  String get wizardWhenRenamed => 'When a file is renamed';

  @override
  String get wizardRenameUpdate => 'Rename';

  @override
  String get wizardRenameCopy => 'Save copy';

  @override
  String get wizardRenameKeep => 'Keep old name';

  @override
  String get wizardRenameSummaryUpdate => 'Rename saved file';

  @override
  String get wizardRenameSummaryCopy => 'Save renamed as copy';

  @override
  String get wizardRenameSummaryKeep => 'Keep original name';

  @override
  String get wizardExpiresIn => 'Invite expires in';

  @override
  String get wizardExpires24h => '24 hours';

  @override
  String get wizardExpires7d => '7 days';

  @override
  String get wizardExpires30d => '30 days';

  @override
  String get wizardSendInvite => 'Send Invite';

  @override
  String get approveDestPathTitle => 'Destination Folder Path';

  @override
  String get approveDestPathLabel => 'Destination folder path';

  @override
  String get approveUseFolder => 'Use Folder';

  @override
  String approveSavedPreset(String name) {
    return 'Saved preset \"$name\"';
  }

  @override
  String get approveChooseFolderFirst =>
      'Choose a destination folder on this device first.';

  @override
  String approveAccepted(String name) {
    return 'Accepted \"$name\".';
  }

  @override
  String approveAcceptedDefaultWarn(String name, String warning) {
    return 'Accepted \"$name\", but could not save default folder ($warning)';
  }

  @override
  String get approveDeclined => 'Declined sync request';

  @override
  String get approveNoFolderSelected => 'No folder selected yet';

  @override
  String get approveTitleOneTime => 'Incoming One-Time Transfer';

  @override
  String get approveTitleContinuous => 'Review Incoming Share';

  @override
  String get approveAcceptReceive => 'Accept & Receive';

  @override
  String get approveAcceptStart => 'Accept & Start';

  @override
  String approveSentOnceBy(String peer) {
    return 'Sent once by $peer';
  }

  @override
  String approveSharedBy(String peer) {
    return 'Shared by $peer';
  }

  @override
  String get approveAutoCompletes => 'Auto-completes once received';

  @override
  String get approveExistingAndNew => 'Existing & new files';

  @override
  String get contractDestDialogTitle => 'Destination Folder';

  @override
  String get contractDestDialogLabel =>
      'Destination folder (leave empty for default)';

  @override
  String get contractEditAliasTitle => 'Rename Sync';

  @override
  String contractEditAliasBody(String name) {
    return 'Set a local name for \"$name\" (leave blank to reset).';
  }

  @override
  String get contractAliasLabel => 'Name';

  @override
  String contractRenamedSnack(String name) {
    return 'Renamed to \"$name\"';
  }

  @override
  String contractAliasCleared(String name) {
    return 'Reset name to \"$name\"';
  }

  @override
  String get contractStopTitle => 'Stop this sync permanently?';

  @override
  String get contractStopBody =>
      'This stops syncing on both devices permanently. Saved files are never deleted.';

  @override
  String get contractStopButton => 'Stop Permanently';

  @override
  String get contractStoppedSnack => 'Sync stopped';

  @override
  String get contractDeleteTitle => 'Delete this sync?';

  @override
  String contractDeleteBody(String name) {
    return 'Remove \"$name\" from this device? Saved files are never deleted.';
  }

  @override
  String contractDeletedSnack(String name) {
    return 'Deleted \"$name\"';
  }

  @override
  String contractMissingFoundSnack(int count) {
    return '$count saved files weren\'t found in previous folders';
  }

  @override
  String get contractUpdatedDefaultSnack =>
      'Using default folder for new files';

  @override
  String get contractUpdatedDestSnack =>
      'Updated destination folder for new files';

  @override
  String get contractUpdatedRulesSnack =>
      'Updated destination & layout for new files';

  @override
  String contractRefreshTitle(String peer) {
    return 'Request Refresh from $peer?';
  }

  @override
  String contractRefreshBody(int count, String peer) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count saved files are missing locally.',
      one: '1 saved file is missing locally.',
    );
    return '$_temp0 Ask $peer to re-send them here? If offline, it starts automatically when reconnected.';
  }

  @override
  String get contractRefreshButton => 'Request Refresh';

  @override
  String contractRefreshSent(String peer) {
    return 'Refresh request sent to $peer';
  }

  @override
  String contractRefreshQueuedSnack(String peer) {
    return 'Queued — $peer will send missing files when it reconnects';
  }

  @override
  String contractRefreshNoneAvail(String peer) {
    return 'Missing files are no longer available unchanged on $peer';
  }

  @override
  String contractRefreshStarting(int available, int total, String peer) {
    return 'Refreshing $available of $total missing files from $peer…';
  }

  @override
  String get contractTitle => 'Sync Details';

  @override
  String get contractNotFound => 'Sync not found';

  @override
  String get contractNotFoundSub => 'This sync no longer exists.';

  @override
  String contractDefaultSuffix(String path) {
    return '$path (default)';
  }

  @override
  String get contractSaveChanges => 'Save Changes';

  @override
  String get contractMoveCancelled => 'Move cancelled';

  @override
  String get contractSourceFolder => 'Source folder';

  @override
  String get contractReceiverLayout => 'Saved folder layout';

  @override
  String contractOrganizedPrivately(String peer) {
    return 'Organized privately by $peer';
  }

  @override
  String contractSendingTo(String peer) {
    return 'Sending to $peer';
  }

  @override
  String contractReceivingFrom(String peer) {
    return 'Receiving from $peer';
  }

  @override
  String contractOriginalName(String name) {
    return 'Original name: $name';
  }

  @override
  String contractProgressSummary(String synced, int pending) {
    return '$synced synced • $pending pending';
  }

  @override
  String get contractUpToDate => 'Already up to date';

  @override
  String contractInviteSent(String peer) {
    return 'Sent sync invite to $peer';
  }

  @override
  String get contractResendInvite => 'Resend Invite';

  @override
  String get contractStopSub =>
      'Stop this sync permanently on both devices. Saved copies stay safe.';

  @override
  String get contractDeleteTileTitle => 'Delete Sync';

  @override
  String get contractDeleteTileSub =>
      'Remove from your list. Saved files stay untouched.';

  @override
  String get contractTechDetails => 'Technical details';

  @override
  String get contractSyncId => 'Sync ID';

  @override
  String get contractProtocol => 'Protocol';

  @override
  String get presetsTitle => 'Organization Presets';

  @override
  String get presetsCreatedSnack => 'Preset created';

  @override
  String get presetsUpdatedSnack => 'Preset updated';

  @override
  String presetsDeleteTitle(String name) {
    return 'Delete \"$name\"?';
  }

  @override
  String get presetsDeleteBody =>
      'Removes this preset. Existing syncs and saved files are not affected.';

  @override
  String presetsDeletedSnack(String name) {
    return 'Deleted \"$name\"';
  }

  @override
  String get presetsRestoreTitle => 'Restore default presets?';

  @override
  String get presetsRestoreBody =>
      'Resets to the 4 built-in presets. Existing syncs are not affected.';

  @override
  String get presetsRestoredSnack => 'Default presets restored';

  @override
  String get presetsNewButton => 'New Preset';

  @override
  String get presetsEmptyTitle => 'No presets yet';

  @override
  String get presetsEmptySub =>
      'Create a preset or restore the defaults to organize incoming files.';

  @override
  String get presetsIntro =>
      'Presets organize incoming files in one tap and stay private on this device.';

  @override
  String get presetsEditTooltip => 'Edit preset';

  @override
  String get presetsDeleteTooltip => 'Delete preset';

  @override
  String get presetEditorPhoto => 'Photo';

  @override
  String get presetEditorVideo => 'Video';

  @override
  String get presetEditorDocument => 'Document';

  @override
  String get presetEditorNoDate => 'No date';

  @override
  String get presetEditorEmptyTemplate => 'Template cannot be empty';

  @override
  String get presetEditorFolderPathOpt => 'Folder path (optional)';

  @override
  String get presetEditorUsePath => 'Use Folder';

  @override
  String get presetEditorDiscardTitle => 'Discard unsaved changes?';

  @override
  String get presetEditorDiscardBody => 'Your changes haven\'t been saved yet.';

  @override
  String get presetEditorKeepEditing => 'Keep Editing';

  @override
  String get presetEditorApplyReturn => 'Apply & Return';

  @override
  String get presetEditorEnterName => 'Enter a name for your preset';

  @override
  String get presetEditorTitleNew => 'New Preset';

  @override
  String get presetEditorTitleEdit => 'Edit Preset';

  @override
  String get presetEditorTitleApprove => 'Customize Organization';

  @override
  String get presetEditorTitleContract => 'Edit Destination & Rules';

  @override
  String get presetEditorSavePreset => 'Save Preset';

  @override
  String get presetEditorApplyRules => 'Apply Rules';

  @override
  String get presetEditorSaveAsTitle => 'Save as reusable preset';

  @override
  String get presetEditorSaveAsSub => 'Reuse this layout for future syncs';

  @override
  String get presetEditorSectionDetails => 'Preset details';

  @override
  String get presetEditorNameLabel => 'Preset name';

  @override
  String get presetEditorNameHint => 'e.g. Home Photo Library';

  @override
  String get presetEditorSubLabel => 'Short subtitle (optional)';

  @override
  String get presetEditorSubHint => 'e.g. Photos by month & device';

  @override
  String get presetEditorIconLabel => 'Icon';

  @override
  String get presetEditorDefaultFolder =>
      'Default destination folder (optional)';

  @override
  String get presetEditorDestFolder => 'Destination folder';

  @override
  String get presetEditorSafLabel => 'Folder (tap Browse to select)';

  @override
  String get presetEditorDesktopLabel =>
      'Folder path (blank for automatic subfolder)';

  @override
  String get presetEditorSafHint => 'Tap Browse to pick a folder';

  @override
  String get presetEditorClearFolder => 'Clear folder';

  @override
  String get presetEditorSectionPattern => 'Folder & filename layout';

  @override
  String presetEditorPatternHint(String example) {
    return 'Use placeholders in folders or filenames, e.g. $example.';
  }

  @override
  String get presetEditorTemplateLabel => 'Template';

  @override
  String get presetEditorLivePreview => 'Live preview';

  @override
  String get presetEditorTimezoneLabel => 'Timezone';

  @override
  String get presetEditorTimezoneHint => 'UTC or Europe/Berlin';

  @override
  String get presetEditorFallbackLabel => 'Fallback when date is missing';

  @override
  String get presetEditorManageTypes => 'File Types';

  @override
  String get presetEditorManageTypesSub =>
      'Choose which file extensions match each type';

  @override
  String get fileTypesTitle => 'File Types';

  @override
  String get fileTypesEnterName => 'Enter a name (e.g. Photos, RAW, Docs)';

  @override
  String fileTypesSavedSnack(String name) {
    return 'Saved \"$name\"';
  }

  @override
  String get fileTypesReassignTitle => 'Move extension?';

  @override
  String fileTypesReassignBody(String message, String name) {
    return '$message.\n\nMove it to \"$name\"?';
  }

  @override
  String get fileTypesReassignButton => 'Move';

  @override
  String fileTypesRenameFallback(String name) {
    return 'Rename \"$name\"';
  }

  @override
  String fileTypesEditTitle(String name) {
    return 'Edit \"$name\"';
  }

  @override
  String get fileTypesAddTitle => 'Add File Type';

  @override
  String get fileTypesCategoryLabel => 'Category name';

  @override
  String get fileTypesCategoryHint => 'e.g. Pictures, Movies, RAW, Docs';

  @override
  String get fileTypesExtLabel => 'File extensions';

  @override
  String get fileTypesExtHint => 'e.g. cr3, dng, nef, arw';

  @override
  String get fileTypesMediaLabel => 'Media types (optional)';

  @override
  String get fileTypesMediaHint => 'e.g. image/x-canon-cr3, image/*';

  @override
  String get fileTypesFallbackHelper =>
      'Catches files that don\'t match another type. You can rename its folder (e.g. OTHER → Misc).';

  @override
  String fileTypesDeleteTitle(String name) {
    return 'Delete \"$name\"?';
  }

  @override
  String get fileTypesDeleteBody =>
      'Future files of this type will go to OTHER. Already saved files are not moved.';

  @override
  String fileTypesDeletedSnack(String name) {
    return 'Deleted \"$name\"';
  }

  @override
  String get fileTypesRestoreTitle => 'Restore default file types?';

  @override
  String get fileTypesRestoreBody =>
      'Resets default types and removes custom ones. Saved files are not affected.';

  @override
  String get fileTypesRestoredSnack => 'Default file types restored';

  @override
  String get fileTypesAddButton => 'Add Type';

  @override
  String get fileTypesIntro =>
      'Group file extensions into folder categories. Applies to newly received files only.';

  @override
  String get fileTypesFallbackBadge => 'All other files';

  @override
  String fileTypesEditTooltip(String name) {
    return 'Edit $name';
  }

  @override
  String fileTypesRenameTooltip(String name) {
    return 'Rename $name';
  }

  @override
  String fileTypesDeleteTooltip(String name) {
    return 'Delete $name';
  }

  @override
  String get logsTitle => 'Diagnostic Logs';

  @override
  String logsSavedSnack(String path) {
    return 'Logs saved to $path';
  }

  @override
  String get logsExportCancelled => 'Export cancelled';

  @override
  String logsExportError(String error) {
    return 'Could not export logs: $error';
  }

  @override
  String get logsCopiedSnack => 'Logs copied';

  @override
  String get logsDownloadButton => 'Download Logs';

  @override
  String get logsCopyTooltip => 'Copy logs';

  @override
  String get logsClearTooltip => 'Clear view';

  @override
  String get logsFilterAll => 'All';

  @override
  String get logsFilterInfo => 'Info';

  @override
  String get logsFilterWarnError => 'Warn / Error';

  @override
  String get logsFollow => 'Follow';

  @override
  String get logsSearchHint => 'Search logs (e.g. sync, device, error)…';

  @override
  String get logsEmptyTitle => 'No matching logs';

  @override
  String get logsEmptySub =>
      'Activity, transfers, and errors will appear here.';

  @override
  String get settingsTitle => 'Settings';

  @override
  String get settingsSectionDevice => 'This Device';

  @override
  String get settingsDeviceName => 'Device Name';

  @override
  String get settingsDeviceNameLabel => 'Display name shown to other devices';

  @override
  String get settingsDeviceNameUpdated => 'Device name updated';

  @override
  String get settingsNetworkAddress => 'Network Address';

  @override
  String get settingsAddressCopied => 'Address copied';

  @override
  String get settingsDeviceId => 'Device ID';

  @override
  String get settingsDeviceIdCopied => 'Device ID copied';

  @override
  String get settingsListeningPort => 'Listening Port';

  @override
  String get settingsPortDialogBody =>
      'Leave empty for automatic, or set a fixed port (e.g. 49210).';

  @override
  String get settingsPortFieldLabel => 'Port (optional)';

  @override
  String get settingsPortHint => 'Automatic';

  @override
  String get settingsPortInvalid => 'Enter a port between 1024 and 65535';

  @override
  String get settingsPortAutoSnack => 'Switched to automatic port';

  @override
  String settingsPortFixedSnack(int port) {
    return 'Listening on port $port';
  }

  @override
  String settingsPortFixed(int port) {
    return 'Fixed ($port)';
  }

  @override
  String get settingsPortDefault => 'Default (49210)';

  @override
  String get settingsWifiDiscovery => 'Wi-Fi Discovery';

  @override
  String get settingsWifiDiscoverySub =>
      'Finds nearby devices automatically on Wi-Fi';

  @override
  String get settingsSectionSync => 'Sync Behavior';

  @override
  String get settingsAutoSync => 'Auto-Sync on Wi-Fi';

  @override
  String get settingsAutoSyncSub =>
      'Sync automatically when devices are on the same network';

  @override
  String get settingsBackgroundPerm => 'Background Sync Permission';

  @override
  String get settingsBackgroundAllowed => 'Allowed — syncs in the background';

  @override
  String get settingsBackgroundRestricted =>
      'Restricted by battery saver — tap to allow';

  @override
  String get settingsResetDirectTitle => 'Reset Direct Link Credentials';

  @override
  String get settingsResetDirectDialogTitle => 'Reset Direct Link Credentials?';

  @override
  String get settingsResetDirectBody =>
      'Creates a new Direct Link QR for this phone. Other phones will need to scan it once to reconnect.';

  @override
  String get settingsResetDirectSub =>
      'Generate a new Direct Link QR for this phone';

  @override
  String get settingsResetDirectButton => 'Reset Credentials';

  @override
  String get settingsResetDirectSnack =>
      'Direct Link credentials reset. Share your new QR next time you host.';

  @override
  String get settingsSectionStorage => 'Storage & Organization';

  @override
  String get settingsDefaultFolder => 'Default Received Folder';

  @override
  String get settingsDefaultFolderUpdated =>
      'Default received folder updated for new syncs.';

  @override
  String get settingsDefaultFolderNotAvailable => 'Not available';

  @override
  String get settingsDefaultFolderNotSet =>
      'Not set — choose a folder on this device for new incoming syncs.';

  @override
  String settingsDefaultFolderConfigured(String path, String freePart) {
    return '$path$freePart\nUsed for new incoming syncs.';
  }

  @override
  String settingsFreeSpace(String size) {
    return ' • $size free';
  }

  @override
  String get settingsAppPrivateOpenError =>
      'This folder is in app-private storage. Choose a shared folder instead.';

  @override
  String get settingsPresetsSubEmpty => 'Manage folder presets';

  @override
  String settingsPresetsSubCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count saved presets',
      one: '1 saved preset',
    );
    return '$_temp0';
  }

  @override
  String get settingsFileTypesSubEmpty => 'Customize file type folders';

  @override
  String get settingsSectionBackup => 'Backup & Restore';

  @override
  String get settingsExportBackup => 'Export Backup';

  @override
  String get settingsExportBackupSub =>
      'Save paired devices and syncs to a file';

  @override
  String get settingsExportDialogBody =>
      'Saves this device\'s identity, paired devices, and syncs to a backup file.';

  @override
  String get settingsExportIncludeHistory => 'Include sync history';

  @override
  String get settingsExportIncludeHistorySub =>
      'Include past file records and activity feed (larger file)';

  @override
  String get settingsExportPassphraseLabel => 'Passphrase (required)';

  @override
  String get settingsExportPassphraseHint =>
      'At least 8 characters to encrypt your device key';

  @override
  String get settingsExportButton => 'Export';

  @override
  String settingsExportedPathSnack(String path, String devices, String syncs) {
    return 'Backup exported to $path ($devices, $syncs)';
  }

  @override
  String settingsExportedSnack(String devices, String syncs) {
    return 'Backup exported ($devices, $syncs)';
  }

  @override
  String get settingsImportBackup => 'Import Backup';

  @override
  String get settingsImportBackupSub =>
      'Restore paired devices and syncs from a file';

  @override
  String get settingsImportInvalid =>
      'Selected file is not a valid ORCSync backup.';

  @override
  String settingsImportReadError(String error) {
    return 'Could not read backup file: $error';
  }

  @override
  String get settingsImportDialogTitle => 'Restore from Backup?';

  @override
  String settingsImportFromDevice(String device) {
    return 'Backup from \"$device\"';
  }

  @override
  String settingsImportCounts(int peers, int syncs) {
    String _temp0 = intl.Intl.pluralLogic(
      peers,
      locale: localeName,
      other: 'devices',
      one: 'device',
    );
    String _temp1 = intl.Intl.pluralLogic(
      syncs,
      locale: localeName,
      other: 'syncs',
      one: 'sync',
    );
    return '$peers paired $_temp0, $syncs $_temp1';
  }

  @override
  String get settingsImportWithHistory => ' (includes history)';

  @override
  String get settingsImportWithoutHistory => ' (without history)';

  @override
  String get settingsImportDialogBody =>
      'Replaces this device\'s paired devices and syncs with the backup. Saved files are never deleted.';

  @override
  String get settingsImportPassphraseLabel => 'Backup passphrase';

  @override
  String get settingsImportButton => 'Restore Backup';

  @override
  String settingsRestoredSnack(String devices, String syncs) {
    return 'Restored $devices and $syncs';
  }

  @override
  String settingsSyncCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count syncs',
      one: '1 sync',
    );
    return '$_temp0';
  }

  @override
  String get settingsSectionAppearance => 'Appearance';

  @override
  String get settingsTheme => 'Theme';

  @override
  String get settingsThemeDark => 'Dark';

  @override
  String get settingsThemeLight => 'Light';

  @override
  String get settingsThemeSystem => 'System';

  @override
  String get settingsLanguage => 'Language';

  @override
  String get settingsLanguageAuto => 'Auto';

  @override
  String get settingsLanguageFollowSystem => 'Follow device language';

  @override
  String get settingsSectionDiagnostics => 'Diagnostics';

  @override
  String get settingsDiagnosticLogsSub => 'View, copy, or export app logs';

  @override
  String get settingsQuitApp => 'Quit ORCSync Completely';

  @override
  String get settingsQuitAppSub => 'Stop background sync and close the app';

  @override
  String get settingsSectionAbout => 'About ORCSync';

  @override
  String settingsAboutVersion(String appVersion, String coreVersion) {
    return 'ORCSync $appVersion • Core $coreVersion';
  }

  @override
  String get settingsAboutNote =>
      'Deleting a file on the sender never deletes copies already saved on the receiver.';

  @override
  String get settingsAboutPrivacyPolicy => 'Privacy Policy';

  @override
  String get settingsAboutPrivacyPolicySub => 'orcsoftware.org/orcsync/privacy';

  @override
  String get settingsAboutWebsite => 'Website & Support';

  @override
  String get settingsAboutWebsiteSub => 'orcsoftware.org/orcsync';

  @override
  String get settingsAboutLicenses => 'Open-Source Licenses';

  @override
  String get settingsAboutLicensesSub => 'Third-party software notices';

  @override
  String settingsAboutLinkCopied(String url) {
    return 'Link copied: $url';
  }

  @override
  String get suggestionPhotosVideos => 'Photos & Videos';

  @override
  String get suggestionDocuments => 'Documents';

  @override
  String get suggestionTypeYearMonth => 'File Type / Year-Month';

  @override
  String get suggestionYearMonth => 'Year / Month';

  @override
  String get suggestionDateFilename => 'Date in Filename';

  @override
  String get suggestionTypeUnsorted => 'File Type / Unsorted';

  @override
  String get suggestionUnsortedFolders => 'Unsorted / Original Folders';
}
