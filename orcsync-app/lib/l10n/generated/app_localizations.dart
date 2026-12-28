// ignore_for_file: deprecated_member_use
import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_nl.dart';
import 'app_localizations_ru.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'generated/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('nl'),
    Locale('ru'),
  ];

  /// No description provided for @appTitle.
  ///
  /// In en, this message translates to:
  /// **'ORCSync'**
  String get appTitle;

  /// No description provided for @commonCancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get commonCancel;

  /// No description provided for @commonSave.
  ///
  /// In en, this message translates to:
  /// **'Save'**
  String get commonSave;

  /// No description provided for @commonApply.
  ///
  /// In en, this message translates to:
  /// **'Apply'**
  String get commonApply;

  /// No description provided for @commonDelete.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get commonDelete;

  /// No description provided for @commonRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get commonRemove;

  /// No description provided for @commonDiscard.
  ///
  /// In en, this message translates to:
  /// **'Discard'**
  String get commonDiscard;

  /// No description provided for @commonRetry.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get commonRetry;

  /// No description provided for @commonRefresh.
  ///
  /// In en, this message translates to:
  /// **'Refresh'**
  String get commonRefresh;

  /// No description provided for @commonDismiss.
  ///
  /// In en, this message translates to:
  /// **'Dismiss'**
  String get commonDismiss;

  /// No description provided for @commonDetails.
  ///
  /// In en, this message translates to:
  /// **'Details'**
  String get commonDetails;

  /// No description provided for @commonReview.
  ///
  /// In en, this message translates to:
  /// **'Review'**
  String get commonReview;

  /// No description provided for @commonDecline.
  ///
  /// In en, this message translates to:
  /// **'Decline'**
  String get commonDecline;

  /// No description provided for @commonTrust.
  ///
  /// In en, this message translates to:
  /// **'Trust'**
  String get commonTrust;

  /// No description provided for @commonPair.
  ///
  /// In en, this message translates to:
  /// **'Pair'**
  String get commonPair;

  /// No description provided for @commonAdd.
  ///
  /// In en, this message translates to:
  /// **'Add'**
  String get commonAdd;

  /// No description provided for @commonChoose.
  ///
  /// In en, this message translates to:
  /// **'Choose'**
  String get commonChoose;

  /// No description provided for @commonChange.
  ///
  /// In en, this message translates to:
  /// **'Change'**
  String get commonChange;

  /// No description provided for @commonBrowse.
  ///
  /// In en, this message translates to:
  /// **'Browse'**
  String get commonBrowse;

  /// No description provided for @commonPaste.
  ///
  /// In en, this message translates to:
  /// **'Paste'**
  String get commonPaste;

  /// No description provided for @commonEdit.
  ///
  /// In en, this message translates to:
  /// **'Edit'**
  String get commonEdit;

  /// No description provided for @commonRename.
  ///
  /// In en, this message translates to:
  /// **'Rename'**
  String get commonRename;

  /// No description provided for @commonReset.
  ///
  /// In en, this message translates to:
  /// **'Reset'**
  String get commonReset;

  /// No description provided for @commonEnd.
  ///
  /// In en, this message translates to:
  /// **'End'**
  String get commonEnd;

  /// No description provided for @commonAllow.
  ///
  /// In en, this message translates to:
  /// **'Allow'**
  String get commonAllow;

  /// No description provided for @commonNotNow.
  ///
  /// In en, this message translates to:
  /// **'Not now'**
  String get commonNotNow;

  /// No description provided for @commonOpenFolder.
  ///
  /// In en, this message translates to:
  /// **'Open Folder'**
  String get commonOpenFolder;

  /// No description provided for @commonOpenFolderTooltip.
  ///
  /// In en, this message translates to:
  /// **'Open folder'**
  String get commonOpenFolderTooltip;

  /// No description provided for @commonSyncNow.
  ///
  /// In en, this message translates to:
  /// **'Sync Now'**
  String get commonSyncNow;

  /// No description provided for @commonSyncing.
  ///
  /// In en, this message translates to:
  /// **'Syncing…'**
  String get commonSyncing;

  /// No description provided for @commonPause.
  ///
  /// In en, this message translates to:
  /// **'Pause'**
  String get commonPause;

  /// No description provided for @commonResume.
  ///
  /// In en, this message translates to:
  /// **'Resume'**
  String get commonResume;

  /// No description provided for @commonScan.
  ///
  /// In en, this message translates to:
  /// **'Scan'**
  String get commonScan;

  /// No description provided for @commonScanning.
  ///
  /// In en, this message translates to:
  /// **'Scanning…'**
  String get commonScanning;

  /// No description provided for @commonLoading.
  ///
  /// In en, this message translates to:
  /// **'Loading…'**
  String get commonLoading;

  /// No description provided for @commonHide.
  ///
  /// In en, this message translates to:
  /// **'Hide'**
  String get commonHide;

  /// No description provided for @commonFull.
  ///
  /// In en, this message translates to:
  /// **'Full'**
  String get commonFull;

  /// No description provided for @commonUnlimited.
  ///
  /// In en, this message translates to:
  /// **'Unlimited'**
  String get commonUnlimited;

  /// No description provided for @commonCustomEllipsis.
  ///
  /// In en, this message translates to:
  /// **'Custom…'**
  String get commonCustomEllipsis;

  /// No description provided for @commonAllFiles.
  ///
  /// In en, this message translates to:
  /// **'All files'**
  String get commonAllFiles;

  /// No description provided for @commonOneTime.
  ///
  /// In en, this message translates to:
  /// **'One-Time'**
  String get commonOneTime;

  /// No description provided for @commonReceiving.
  ///
  /// In en, this message translates to:
  /// **'Receiving'**
  String get commonReceiving;

  /// No description provided for @commonSending.
  ///
  /// In en, this message translates to:
  /// **'Sending'**
  String get commonSending;

  /// No description provided for @commonReceived.
  ///
  /// In en, this message translates to:
  /// **'Received'**
  String get commonReceived;

  /// No description provided for @commonSent.
  ///
  /// In en, this message translates to:
  /// **'Sent'**
  String get commonSent;

  /// No description provided for @commonIncoming.
  ///
  /// In en, this message translates to:
  /// **'Incoming'**
  String get commonIncoming;

  /// No description provided for @commonOutgoing.
  ///
  /// In en, this message translates to:
  /// **'Outgoing'**
  String get commonOutgoing;

  /// No description provided for @commonSystem.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get commonSystem;

  /// No description provided for @commonThisDevice.
  ///
  /// In en, this message translates to:
  /// **'This Device'**
  String get commonThisDevice;

  /// No description provided for @commonOtherDevice.
  ///
  /// In en, this message translates to:
  /// **'the other device'**
  String get commonOtherDevice;

  /// No description provided for @commonUnnamedDevice.
  ///
  /// In en, this message translates to:
  /// **'Unnamed Device'**
  String get commonUnnamedDevice;

  /// No description provided for @commonOrcsyncDevice.
  ///
  /// In en, this message translates to:
  /// **'ORCSync Device'**
  String get commonOrcsyncDevice;

  /// No description provided for @commonFolder.
  ///
  /// In en, this message translates to:
  /// **'Folder'**
  String get commonFolder;

  /// No description provided for @commonLocalFolder.
  ///
  /// In en, this message translates to:
  /// **'Local folder'**
  String get commonLocalFolder;

  /// No description provided for @commonAndroidFolder.
  ///
  /// In en, this message translates to:
  /// **'Android folder'**
  String get commonAndroidFolder;

  /// No description provided for @commonDefaultFolder.
  ///
  /// In en, this message translates to:
  /// **'Default folder'**
  String get commonDefaultFolder;

  /// No description provided for @commonSavedFolder.
  ///
  /// In en, this message translates to:
  /// **'Saved Folder'**
  String get commonSavedFolder;

  /// No description provided for @commonSavedSync.
  ///
  /// In en, this message translates to:
  /// **'Saved Sync'**
  String get commonSavedSync;

  /// No description provided for @commonSync.
  ///
  /// In en, this message translates to:
  /// **'Sync'**
  String get commonSync;

  /// No description provided for @commonLogs.
  ///
  /// In en, this message translates to:
  /// **'Logs'**
  String get commonLogs;

  /// No description provided for @commonViewLogs.
  ///
  /// In en, this message translates to:
  /// **'View Logs'**
  String get commonViewLogs;

  /// No description provided for @commonSettings.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get commonSettings;

  /// No description provided for @commonDirectLink.
  ///
  /// In en, this message translates to:
  /// **'Direct Link'**
  String get commonDirectLink;

  /// No description provided for @commonRestoreDefaults.
  ///
  /// In en, this message translates to:
  /// **'Restore Defaults'**
  String get commonRestoreDefaults;

  /// No description provided for @commonMoreOptions.
  ///
  /// In en, this message translates to:
  /// **'More options'**
  String get commonMoreOptions;

  /// No description provided for @commonCouldNotOpenFolder.
  ///
  /// In en, this message translates to:
  /// **'Could not open folder ({path})'**
  String commonCouldNotOpenFolder(String path);

  /// No description provided for @commonCouldNotOpenNamedFolder.
  ///
  /// In en, this message translates to:
  /// **'Could not open \"{name}\" ({path})'**
  String commonCouldNotOpenNamedFolder(String name, String path);

  /// No description provided for @commonFileCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 file} other{{count} files}}'**
  String commonFileCount(int count);

  /// No description provided for @commonDeviceCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 device} other{{count} devices}}'**
  String commonDeviceCount(int count);

  /// No description provided for @commonSyncRuleCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 sync rule} other{{count} sync rules}}'**
  String commonSyncRuleCount(int count);

  /// No description provided for @statusOnline.
  ///
  /// In en, this message translates to:
  /// **'Online'**
  String get statusOnline;

  /// No description provided for @statusOffline.
  ///
  /// In en, this message translates to:
  /// **'Offline'**
  String get statusOffline;

  /// No description provided for @statusChecking.
  ///
  /// In en, this message translates to:
  /// **'Checking…'**
  String get statusChecking;

  /// No description provided for @statusRevoked.
  ///
  /// In en, this message translates to:
  /// **'Revoked'**
  String get statusRevoked;

  /// No description provided for @statusWifi.
  ///
  /// In en, this message translates to:
  /// **'Wi-Fi'**
  String get statusWifi;

  /// No description provided for @statusActive.
  ///
  /// In en, this message translates to:
  /// **'Active'**
  String get statusActive;

  /// No description provided for @statusExpired.
  ///
  /// In en, this message translates to:
  /// **'Expired'**
  String get statusExpired;

  /// No description provided for @statusPendingApproval.
  ///
  /// In en, this message translates to:
  /// **'Pending Approval'**
  String get statusPendingApproval;

  /// No description provided for @statusPaused.
  ///
  /// In en, this message translates to:
  /// **'Paused'**
  String get statusPaused;

  /// No description provided for @statusDeclined.
  ///
  /// In en, this message translates to:
  /// **'Declined'**
  String get statusDeclined;

  /// No description provided for @statusStopped.
  ///
  /// In en, this message translates to:
  /// **'Stopped'**
  String get statusStopped;

  /// No description provided for @statusCompleted.
  ///
  /// In en, this message translates to:
  /// **'Completed'**
  String get statusCompleted;

  /// No description provided for @statusUnknown.
  ///
  /// In en, this message translates to:
  /// **'Unknown'**
  String get statusUnknown;

  /// No description provided for @statusInSync.
  ///
  /// In en, this message translates to:
  /// **'In Sync'**
  String get statusInSync;

  /// No description provided for @statusCheckingFiles.
  ///
  /// In en, this message translates to:
  /// **'Checking Files'**
  String get statusCheckingFiles;

  /// No description provided for @statusOutOfSync.
  ///
  /// In en, this message translates to:
  /// **'Out of Sync'**
  String get statusOutOfSync;

  /// No description provided for @statusMovingFiles.
  ///
  /// In en, this message translates to:
  /// **'Moving Files'**
  String get statusMovingFiles;

  /// No description provided for @statusFilesMissing.
  ///
  /// In en, this message translates to:
  /// **'Files Missing'**
  String get statusFilesMissing;

  /// No description provided for @statusMoveCancelled.
  ///
  /// In en, this message translates to:
  /// **'Move Cancelled'**
  String get statusMoveCancelled;

  /// No description provided for @statusMoveFailed.
  ///
  /// In en, this message translates to:
  /// **'Move Failed'**
  String get statusMoveFailed;

  /// No description provided for @timeNeverSynced.
  ///
  /// In en, this message translates to:
  /// **'Never synced'**
  String get timeNeverSynced;

  /// No description provided for @timeJustNow.
  ///
  /// In en, this message translates to:
  /// **'Just now'**
  String get timeJustNow;

  /// No description provided for @timeMinutesAgo.
  ///
  /// In en, this message translates to:
  /// **'{count}m ago'**
  String timeMinutesAgo(int count);

  /// No description provided for @timeHoursAgo.
  ///
  /// In en, this message translates to:
  /// **'{count}h ago'**
  String timeHoursAgo(int count);

  /// No description provided for @timeDaysAgo.
  ///
  /// In en, this message translates to:
  /// **'{count}d ago'**
  String timeDaysAgo(int count);

  /// No description provided for @timeEarlier.
  ///
  /// In en, this message translates to:
  /// **'Earlier'**
  String get timeEarlier;

  /// No description provided for @timeToday.
  ///
  /// In en, this message translates to:
  /// **'Today'**
  String get timeToday;

  /// No description provided for @timeYesterday.
  ///
  /// In en, this message translates to:
  /// **'Yesterday'**
  String get timeYesterday;

  /// No description provided for @homeTabDevices.
  ///
  /// In en, this message translates to:
  /// **'Devices'**
  String get homeTabDevices;

  /// No description provided for @homeTabFeed.
  ///
  /// In en, this message translates to:
  /// **'Feed'**
  String get homeTabFeed;

  /// No description provided for @homeTabFolders.
  ///
  /// In en, this message translates to:
  /// **'Folders'**
  String get homeTabFolders;

  /// No description provided for @homeTitleDevices.
  ///
  /// In en, this message translates to:
  /// **'Devices'**
  String get homeTitleDevices;

  /// No description provided for @homeTitleSync.
  ///
  /// In en, this message translates to:
  /// **'ORCSync'**
  String get homeTitleSync;

  /// No description provided for @homeTitleFolders.
  ///
  /// In en, this message translates to:
  /// **'Folders'**
  String get homeTitleFolders;

  /// No description provided for @homeStarting.
  ///
  /// In en, this message translates to:
  /// **'Starting ORCSync…'**
  String get homeStarting;

  /// No description provided for @homePairDevice.
  ///
  /// In en, this message translates to:
  /// **'Pair Device'**
  String get homePairDevice;

  /// No description provided for @homeNewSync.
  ///
  /// In en, this message translates to:
  /// **'Send'**
  String get homeNewSync;

  /// No description provided for @homeDirectLinkBanner.
  ///
  /// In en, this message translates to:
  /// **'Direct Link active • {detail}'**
  String homeDirectLinkBanner(String detail);

  /// No description provided for @homeStartupFolderTitle.
  ///
  /// In en, this message translates to:
  /// **'Choose Save Folder'**
  String get homeStartupFolderTitle;

  /// No description provided for @homeStartupFolderBody.
  ///
  /// In en, this message translates to:
  /// **'Choose where to save received files (for example, Download/ORCSync) so incoming syncs work right away.'**
  String get homeStartupFolderBody;

  /// No description provided for @homeStartupFolderGrant.
  ///
  /// In en, this message translates to:
  /// **'Grant Access'**
  String get homeStartupFolderGrant;

  /// No description provided for @homeStartupFolderSaved.
  ///
  /// In en, this message translates to:
  /// **'Default save folder set to {path}'**
  String homeStartupFolderSaved(String path);

  /// No description provided for @errorPeerUnavailableTitle.
  ///
  /// In en, this message translates to:
  /// **'Can\'t reach {peer}'**
  String errorPeerUnavailableTitle(String peer);

  /// No description provided for @errorPeerUnavailableDetail.
  ///
  /// In en, this message translates to:
  /// **'Check that both devices are on the same Wi-Fi network.'**
  String get errorPeerUnavailableDetail;

  /// No description provided for @errorRemotePermissionTitle.
  ///
  /// In en, this message translates to:
  /// **'Destination permission denied'**
  String get errorRemotePermissionTitle;

  /// No description provided for @errorRemotePermissionDetail.
  ///
  /// In en, this message translates to:
  /// **'ORCSync on {peer} could not write to its destination folder ({message}).'**
  String errorRemotePermissionDetail(String peer, String message);

  /// No description provided for @errorFolderAccessTitle.
  ///
  /// In en, this message translates to:
  /// **'Folder access needed'**
  String get errorFolderAccessTitle;

  /// No description provided for @errorFolderAccessDetail.
  ///
  /// In en, this message translates to:
  /// **'ORCSync no longer has permission to read {folder}.'**
  String errorFolderAccessDetail(String folder);

  /// No description provided for @errorRegrantAccess.
  ///
  /// In en, this message translates to:
  /// **'Re-grant Access'**
  String get errorRegrantAccess;

  /// No description provided for @errorRemoteUnavailableTitle.
  ///
  /// In en, this message translates to:
  /// **'Destination unavailable'**
  String get errorRemoteUnavailableTitle;

  /// No description provided for @errorRemoteUnavailableDetail.
  ///
  /// In en, this message translates to:
  /// **'The destination folder on {peer} is not available right now.'**
  String errorRemoteUnavailableDetail(String peer);

  /// No description provided for @errorFolderUnavailableTitle.
  ///
  /// In en, this message translates to:
  /// **'Folder unavailable'**
  String get errorFolderUnavailableTitle;

  /// No description provided for @errorFolderUnavailableDetail.
  ///
  /// In en, this message translates to:
  /// **'{folder} is not available right now.'**
  String errorFolderUnavailableDetail(String folder);

  /// No description provided for @errorStorageFullTitle.
  ///
  /// In en, this message translates to:
  /// **'Storage full'**
  String get errorStorageFullTitle;

  /// No description provided for @errorStorageFullDetail.
  ///
  /// In en, this message translates to:
  /// **'Not enough storage space to continue syncing.'**
  String get errorStorageFullDetail;

  /// No description provided for @errorCheckStorage.
  ///
  /// In en, this message translates to:
  /// **'Check Storage'**
  String get errorCheckStorage;

  /// No description provided for @errorOutOfDateTitle.
  ///
  /// In en, this message translates to:
  /// **'Sync rule out of date'**
  String get errorOutOfDateTitle;

  /// No description provided for @errorOutOfDateDetail.
  ///
  /// In en, this message translates to:
  /// **'This sync no longer matches {peer}\'s settings.'**
  String errorOutOfDateDetail(String peer);

  /// No description provided for @errorIntegrityTitle.
  ///
  /// In en, this message translates to:
  /// **'Verification failed'**
  String get errorIntegrityTitle;

  /// No description provided for @errorIntegrityDetail.
  ///
  /// In en, this message translates to:
  /// **'A file failed verification and was not saved.'**
  String get errorIntegrityDetail;

  /// No description provided for @errorUnsupportedTitle.
  ///
  /// In en, this message translates to:
  /// **'Option not supported'**
  String get errorUnsupportedTitle;

  /// No description provided for @errorUnsupportedDetail.
  ///
  /// In en, this message translates to:
  /// **'{peer} doesn\'t support one of the options in this sync.'**
  String errorUnsupportedDetail(String peer);

  /// No description provided for @errorAdjustOptions.
  ///
  /// In en, this message translates to:
  /// **'Adjust Options'**
  String get errorAdjustOptions;

  /// No description provided for @errorRevokedTitle.
  ///
  /// In en, this message translates to:
  /// **'Sync stopped'**
  String get errorRevokedTitle;

  /// No description provided for @errorRevokedDetail.
  ///
  /// In en, this message translates to:
  /// **'This sync was permanently stopped on {peer}.'**
  String errorRevokedDetail(String peer);

  /// No description provided for @errorValidationTitle.
  ///
  /// In en, this message translates to:
  /// **'Invalid input'**
  String get errorValidationTitle;

  /// No description provided for @errorGenericTitle.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong'**
  String get errorGenericTitle;

  /// No description provided for @errorActionFailedTitle.
  ///
  /// In en, this message translates to:
  /// **'Action failed'**
  String get errorActionFailedTitle;

  /// No description provided for @errorDeviceUnreachable.
  ///
  /// In en, this message translates to:
  /// **'Device unreachable'**
  String get errorDeviceUnreachable;

  /// No description provided for @securityCodeLabel.
  ///
  /// In en, this message translates to:
  /// **'Security Code'**
  String get securityCodeLabel;

  /// No description provided for @securityCodeTapFull.
  ///
  /// In en, this message translates to:
  /// **'Tap to show full security code'**
  String get securityCodeTapFull;

  /// No description provided for @securityCodeCopyFull.
  ///
  /// In en, this message translates to:
  /// **'Copy full security code'**
  String get securityCodeCopyFull;

  /// No description provided for @securityCodeCopied.
  ///
  /// In en, this message translates to:
  /// **'Security code copied'**
  String get securityCodeCopied;

  /// No description provided for @sizeLimitCustomTitle.
  ///
  /// In en, this message translates to:
  /// **'Custom max file size'**
  String get sizeLimitCustomTitle;

  /// No description provided for @sizeLimitInputLabel.
  ///
  /// In en, this message translates to:
  /// **'Size ({unit})'**
  String sizeLimitInputLabel(String unit);

  /// No description provided for @sizeLimitHintGb.
  ///
  /// In en, this message translates to:
  /// **'e.g. 25'**
  String get sizeLimitHintGb;

  /// No description provided for @sizeLimitHintMb.
  ///
  /// In en, this message translates to:
  /// **'e.g. 750'**
  String get sizeLimitHintMb;

  /// No description provided for @sizeLimitCustomSelected.
  ///
  /// In en, this message translates to:
  /// **'Custom ({size})'**
  String sizeLimitCustomSelected(String size);

  /// No description provided for @sizeLimitNoLimit.
  ///
  /// In en, this message translates to:
  /// **'No size limit'**
  String get sizeLimitNoLimit;

  /// No description provided for @sizeLimitMax.
  ///
  /// In en, this message translates to:
  /// **'Max {size}'**
  String sizeLimitMax(String size);

  /// No description provided for @collisionSectionTitle.
  ///
  /// In en, this message translates to:
  /// **'Same-Name File Updates'**
  String get collisionSectionTitle;

  /// No description provided for @collisionSectionSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Choose how updated files with the same name are saved here.'**
  String get collisionSectionSubtitle;

  /// No description provided for @collisionReplaceTitle.
  ///
  /// In en, this message translates to:
  /// **'Replace existing file'**
  String get collisionReplaceTitle;

  /// No description provided for @collisionReplaceSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Default • Updates the synced copy. Locally edited files stay untouched.'**
  String get collisionReplaceSubtitle;

  /// No description provided for @collisionRenameTitle.
  ///
  /// In en, this message translates to:
  /// **'Keep latest & timestamp previous'**
  String get collisionRenameTitle;

  /// No description provided for @collisionRenameSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Latest keeps the original name; the previous copy gets a date added.'**
  String get collisionRenameSubtitle;

  /// No description provided for @collisionAddTitle.
  ///
  /// In en, this message translates to:
  /// **'Keep both (timestamp new)'**
  String get collisionAddTitle;

  /// No description provided for @collisionAddSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Existing file stays untouched; the new copy gets a date added.'**
  String get collisionAddSubtitle;

  /// No description provided for @collisionPreviewAdd.
  ///
  /// In en, this message translates to:
  /// **'Existing: {filename}  •  New saved as: {stamped}'**
  String collisionPreviewAdd(String filename, String stamped);

  /// No description provided for @collisionPreviewRename.
  ///
  /// In en, this message translates to:
  /// **'Latest: {filename}  •  Previous moved to: {stamped}'**
  String collisionPreviewRename(String filename, String stamped);

  /// No description provided for @collisionPreviewReplace.
  ///
  /// In en, this message translates to:
  /// **'Latest overwrites synced copy at: {filename}'**
  String collisionPreviewReplace(String filename);

  /// No description provided for @cycleLoopBlockedTitle.
  ///
  /// In en, this message translates to:
  /// **'Sync loop prevented'**
  String get cycleLoopBlockedTitle;

  /// No description provided for @cycleLoopSendingBody.
  ///
  /// In en, this message translates to:
  /// **'This folder already receives \"{syncLabel}\" from {peer}. Sharing it back would create a loop — pick a different folder.'**
  String cycleLoopSendingBody(String syncLabel, String peer);

  /// No description provided for @cycleLoopReceivingBody.
  ///
  /// In en, this message translates to:
  /// **'This folder already sends \"{syncLabel}\" to {peer}. Saving files here would create a loop — pick a different folder.'**
  String cycleLoopReceivingBody(String syncLabel, String peer);

  /// No description provided for @cycleRelayTitle.
  ///
  /// In en, this message translates to:
  /// **'Forwarding to another device'**
  String get cycleRelayTitle;

  /// No description provided for @cycleRelayBody.
  ///
  /// In en, this message translates to:
  /// **'This folder already receives \"{syncLabel}\" from {peer}. Sharing it to another device is fine — ORCSync prevents loops automatically.'**
  String cycleRelayBody(String syncLabel, String peer);

  /// No description provided for @cycleAnotherSync.
  ///
  /// In en, this message translates to:
  /// **'another sync'**
  String get cycleAnotherSync;

  /// No description provided for @cycleAnotherDevice.
  ///
  /// In en, this message translates to:
  /// **'another device'**
  String get cycleAnotherDevice;

  /// No description provided for @presetKeepFoldersName.
  ///
  /// In en, this message translates to:
  /// **'Keep Folders'**
  String get presetKeepFoldersName;

  /// No description provided for @presetKeepFoldersSub.
  ///
  /// In en, this message translates to:
  /// **'Original folders'**
  String get presetKeepFoldersSub;

  /// No description provided for @presetByDateName.
  ///
  /// In en, this message translates to:
  /// **'By Date'**
  String get presetByDateName;

  /// No description provided for @presetByDateSub.
  ///
  /// In en, this message translates to:
  /// **'Year / Month'**
  String get presetByDateSub;

  /// No description provided for @presetTypeDateName.
  ///
  /// In en, this message translates to:
  /// **'Type & Date'**
  String get presetTypeDateName;

  /// No description provided for @presetTypeDateSub.
  ///
  /// In en, this message translates to:
  /// **'PHOTO / 2026-11'**
  String get presetTypeDateSub;

  /// No description provided for @presetSenderDateName.
  ///
  /// In en, this message translates to:
  /// **'By Sender & Date'**
  String get presetSenderDateName;

  /// No description provided for @presetSenderDateSub.
  ///
  /// In en, this message translates to:
  /// **'Device / Month'**
  String get presetSenderDateSub;

  /// No description provided for @incomingSaveDestination.
  ///
  /// In en, this message translates to:
  /// **'Save destination'**
  String get incomingSaveDestination;

  /// No description provided for @incomingChooseFolder.
  ///
  /// In en, this message translates to:
  /// **'Choose Folder'**
  String get incomingChooseFolder;

  /// No description provided for @incomingAndroidPickHint.
  ///
  /// In en, this message translates to:
  /// **'Pick a folder on this device (such as Download/ORCSync) so saved files stay visible in your file manager.'**
  String get incomingAndroidPickHint;

  /// No description provided for @incomingAppPrivateNotice.
  ///
  /// In en, this message translates to:
  /// **'Saved in app-private storage (hidden from file managers).'**
  String get incomingAppPrivateNotice;

  /// No description provided for @incomingMoveToShared.
  ///
  /// In en, this message translates to:
  /// **'Move to Shared Folder'**
  String get incomingMoveToShared;

  /// No description provided for @incomingSetDefault.
  ///
  /// In en, this message translates to:
  /// **'Use as default folder for new syncs'**
  String get incomingSetDefault;

  /// No description provided for @incomingSelectFolderHint.
  ///
  /// In en, this message translates to:
  /// **'Choose a folder…'**
  String get incomingSelectFolderHint;

  /// No description provided for @incomingOtherFolder.
  ///
  /// In en, this message translates to:
  /// **'Other folder…'**
  String get incomingOtherFolder;

  /// No description provided for @incomingOrganizeFiles.
  ///
  /// In en, this message translates to:
  /// **'Organize files'**
  String get incomingOrganizeFiles;

  /// No description provided for @incomingCustomLayout.
  ///
  /// In en, this message translates to:
  /// **'Custom layout'**
  String get incomingCustomLayout;

  /// No description provided for @incomingCustomize.
  ///
  /// In en, this message translates to:
  /// **'Customize…'**
  String get incomingCustomize;

  /// No description provided for @incomingCustomActiveHint.
  ///
  /// In en, this message translates to:
  /// **'Using custom layout. Tap a preset below to switch.'**
  String get incomingCustomActiveHint;

  /// No description provided for @incomingTemplateIssue.
  ///
  /// In en, this message translates to:
  /// **'Folder pattern issue'**
  String get incomingTemplateIssue;

  /// No description provided for @incomingExampleFile.
  ///
  /// In en, this message translates to:
  /// **'Example saved file'**
  String get incomingExampleFile;

  /// No description provided for @incomingPrivacyNote.
  ///
  /// In en, this message translates to:
  /// **'Your save folder and layout stay private on this device.'**
  String get incomingPrivacyNote;

  /// No description provided for @incomingUnlimitedSize.
  ///
  /// In en, this message translates to:
  /// **'Unlimited file size'**
  String get incomingUnlimitedSize;

  /// No description provided for @incomingSharingPreview.
  ///
  /// In en, this message translates to:
  /// **'Sharing layout preview'**
  String get incomingSharingPreview;

  /// No description provided for @incomingLayoutPrivate.
  ///
  /// In en, this message translates to:
  /// **'Layout private'**
  String get incomingLayoutPrivate;

  /// No description provided for @incomingMaxAcceptedSize.
  ///
  /// In en, this message translates to:
  /// **'Max file size'**
  String get incomingMaxAcceptedSize;

  /// No description provided for @incomingSharePreviewTitle.
  ///
  /// In en, this message translates to:
  /// **'Share folder layout preview with sender'**
  String get incomingSharePreviewTitle;

  /// No description provided for @incomingSharePreviewSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Off by default.'**
  String get incomingSharePreviewSubtitle;

  /// No description provided for @transferSending.
  ///
  /// In en, this message translates to:
  /// **'Sending'**
  String get transferSending;

  /// No description provided for @transferReceiving.
  ///
  /// In en, this message translates to:
  /// **'Receiving'**
  String get transferReceiving;

  /// No description provided for @transferHeader.
  ///
  /// In en, this message translates to:
  /// **'{direction} • {current} / {total} files • {bytes}'**
  String transferHeader(String direction, int current, int total, String bytes);

  /// No description provided for @transferVerifyingFile.
  ///
  /// In en, this message translates to:
  /// **'Verifying {fileName}…'**
  String transferVerifyingFile(String fileName);

  /// No description provided for @transferLiveCounterReceiving.
  ///
  /// In en, this message translates to:
  /// **'Receiving {done} of {total} files'**
  String transferLiveCounterReceiving(int done, int total);

  /// No description provided for @transferLiveCounterSending.
  ///
  /// In en, this message translates to:
  /// **'Sending {done} of {total} files'**
  String transferLiveCounterSending(int done, int total);

  /// No description provided for @transferReceivingEllipsis.
  ///
  /// In en, this message translates to:
  /// **'Receiving files…'**
  String get transferReceivingEllipsis;

  /// No description provided for @transferSendingEllipsis.
  ///
  /// In en, this message translates to:
  /// **'Sending files…'**
  String get transferSendingEllipsis;

  /// No description provided for @transferringEllipsis.
  ///
  /// In en, this message translates to:
  /// **'Transferring…'**
  String get transferringEllipsis;

  /// No description provided for @migrationMovingBanner.
  ///
  /// In en, this message translates to:
  /// **'Moving saved files for \"{name}\" • {moved} / {total} moved{missingPart}'**
  String migrationMovingBanner(
    String name,
    int moved,
    int total,
    String missingPart,
  );

  /// No description provided for @migrationMissingSuffix.
  ///
  /// In en, this message translates to:
  /// **' • {count} not found locally'**
  String migrationMissingSuffix(int count);

  /// No description provided for @migrationCheckingBanner.
  ///
  /// In en, this message translates to:
  /// **'Checking saved files for \"{name}\"…'**
  String migrationCheckingBanner(String name);

  /// No description provided for @migrationPartialMissingBanner.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t find all files for \"{name}\" — {moved} moved, {missing} not found locally'**
  String migrationPartialMissingBanner(String name, int moved, int missing);

  /// No description provided for @migrationFailedBanner.
  ///
  /// In en, this message translates to:
  /// **'Could not finish moving saved files for \"{name}\"'**
  String migrationFailedBanner(String name);

  /// No description provided for @migrationOutOfSyncBanner.
  ///
  /// In en, this message translates to:
  /// **'Folder is out of sync for \"{name}\" — saved files need moving'**
  String migrationOutOfSyncBanner(String name);

  /// No description provided for @migrationReorganize.
  ///
  /// In en, this message translates to:
  /// **'Reorganize'**
  String get migrationReorganize;

  /// No description provided for @migrationCardTitle.
  ///
  /// In en, this message translates to:
  /// **'Saved Files'**
  String get migrationCardTitle;

  /// No description provided for @migrationMovingProgress.
  ///
  /// In en, this message translates to:
  /// **'Moving saved files • {moved} / {total} moved'**
  String migrationMovingProgress(int moved, int total);

  /// No description provided for @migrationChecking.
  ///
  /// In en, this message translates to:
  /// **'Checking saved files…'**
  String get migrationChecking;

  /// No description provided for @migrationMovingFile.
  ///
  /// In en, this message translates to:
  /// **'Moving {fileName}…'**
  String migrationMovingFile(String fileName);

  /// No description provided for @migrationAllInPlace.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{All 1 saved file is in place.} other{All {count} saved files are in place.}}'**
  String migrationAllInPlace(int count);

  /// No description provided for @migrationMissingSummary.
  ///
  /// In en, this message translates to:
  /// **'Moved {moved}, {missing} not found on this device.'**
  String migrationMissingSummary(int moved, int missing);

  /// No description provided for @migrationMetricInPlace.
  ///
  /// In en, this message translates to:
  /// **'In place: {count}'**
  String migrationMetricInPlace(int count);

  /// No description provided for @migrationMetricMoved.
  ///
  /// In en, this message translates to:
  /// **'Moved: {count}'**
  String migrationMetricMoved(int count);

  /// No description provided for @migrationMetricRenamed.
  ///
  /// In en, this message translates to:
  /// **'Renamed to avoid overwrite: {count}'**
  String migrationMetricRenamed(int count);

  /// No description provided for @migrationMetricMissing.
  ///
  /// In en, this message translates to:
  /// **'Not found locally: {count}'**
  String migrationMetricMissing(int count);

  /// No description provided for @migrationMetricSkipped.
  ///
  /// In en, this message translates to:
  /// **'Skipped (missing date): {count}'**
  String migrationMetricSkipped(int count);

  /// No description provided for @migrationConflictNote.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 file was renamed with a unique suffix to avoid overwriting existing files.} other{{count} files were renamed with a unique suffix to avoid overwriting existing files.}}'**
  String migrationConflictNote(int count);

  /// No description provided for @migrationIdleHint.
  ///
  /// In en, this message translates to:
  /// **'Check that saved files match your current folder and layout.'**
  String get migrationIdleHint;

  /// No description provided for @migrationCancelMove.
  ///
  /// In en, this message translates to:
  /// **'Cancel Move'**
  String get migrationCancelMove;

  /// No description provided for @migrationCheckReorganize.
  ///
  /// In en, this message translates to:
  /// **'Check & Reorganize'**
  String get migrationCheckReorganize;

  /// No description provided for @migrationRefreshingFrom.
  ///
  /// In en, this message translates to:
  /// **'Refreshing from {peer}…'**
  String migrationRefreshingFrom(String peer);

  /// No description provided for @migrationRequestRefreshFrom.
  ///
  /// In en, this message translates to:
  /// **'Request Refresh from {peer}'**
  String migrationRequestRefreshFrom(String peer);

  /// No description provided for @migrationAcknowledgeDismiss.
  ///
  /// In en, this message translates to:
  /// **'Acknowledge & Dismiss'**
  String get migrationAcknowledgeDismiss;

  /// No description provided for @migrationRefreshUnavailable.
  ///
  /// In en, this message translates to:
  /// **'Refresh isn\'t available for \'New files only\' syncs.'**
  String get migrationRefreshUnavailable;

  /// No description provided for @migrationRefreshQueued.
  ///
  /// In en, this message translates to:
  /// **'Queued for {peer} ({count} missing) — starts when it reconnects.'**
  String migrationRefreshQueued(String peer, int count);

  /// No description provided for @migrationRefreshInProgress.
  ///
  /// In en, this message translates to:
  /// **'Refreshing from {peer} • {restored} / {total} restored…'**
  String migrationRefreshInProgress(String peer, int restored, int total);

  /// No description provided for @migrationRefreshDone.
  ///
  /// In en, this message translates to:
  /// **'Restored all {count} missing files from {peer}.'**
  String migrationRefreshDone(int count, String peer);

  /// No description provided for @migrationRefreshPartial.
  ///
  /// In en, this message translates to:
  /// **'Restored {restored} of {total} missing files • {unavailable} changed or removed on {peer}.'**
  String migrationRefreshPartial(
    int restored,
    int total,
    int unavailable,
    String peer,
  );

  /// No description provided for @migrationRefreshCancelled.
  ///
  /// In en, this message translates to:
  /// **'Refresh cancelled.'**
  String get migrationRefreshCancelled;

  /// No description provided for @migrationRefreshFailed.
  ///
  /// In en, this message translates to:
  /// **'Refresh failed.'**
  String get migrationRefreshFailed;

  /// No description provided for @feedPillOneTime.
  ///
  /// In en, this message translates to:
  /// **'One-Time Transfer'**
  String get feedPillOneTime;

  /// No description provided for @feedPillShareRequest.
  ///
  /// In en, this message translates to:
  /// **'Share Request'**
  String get feedPillShareRequest;

  /// No description provided for @feedPillMissingFiles.
  ///
  /// In en, this message translates to:
  /// **'Missing Files'**
  String get feedPillMissingFiles;

  /// No description provided for @feedPillReceiveError.
  ///
  /// In en, this message translates to:
  /// **'Receive Error'**
  String get feedPillReceiveError;

  /// No description provided for @feedPillSendError.
  ///
  /// In en, this message translates to:
  /// **'Send Error'**
  String get feedPillSendError;

  /// No description provided for @feedReviewAccept.
  ///
  /// In en, this message translates to:
  /// **'Review & Accept'**
  String get feedReviewAccept;

  /// No description provided for @feedRetryNow.
  ///
  /// In en, this message translates to:
  /// **'Retry Now'**
  String get feedRetryNow;

  /// No description provided for @feedAcknowledge.
  ///
  /// In en, this message translates to:
  /// **'Acknowledge'**
  String get feedAcknowledge;

  /// No description provided for @feedRefreshFromSender.
  ///
  /// In en, this message translates to:
  /// **'Refresh from Sender'**
  String get feedRefreshFromSender;

  /// No description provided for @feedMoreFiles.
  ///
  /// In en, this message translates to:
  /// **'{files} + {extra} more'**
  String feedMoreFiles(String files, int extra);

  /// No description provided for @iconLabelFolders.
  ///
  /// In en, this message translates to:
  /// **'Folders'**
  String get iconLabelFolders;

  /// No description provided for @iconLabelCalendar.
  ///
  /// In en, this message translates to:
  /// **'Calendar'**
  String get iconLabelCalendar;

  /// No description provided for @iconLabelMedia.
  ///
  /// In en, this message translates to:
  /// **'Media'**
  String get iconLabelMedia;

  /// No description provided for @iconLabelPeople.
  ///
  /// In en, this message translates to:
  /// **'People'**
  String get iconLabelPeople;

  /// No description provided for @iconLabelCamera.
  ///
  /// In en, this message translates to:
  /// **'Camera'**
  String get iconLabelCamera;

  /// No description provided for @iconLabelVideo.
  ///
  /// In en, this message translates to:
  /// **'Video'**
  String get iconLabelVideo;

  /// No description provided for @iconLabelAudio.
  ///
  /// In en, this message translates to:
  /// **'Audio'**
  String get iconLabelAudio;

  /// No description provided for @iconLabelDocuments.
  ///
  /// In en, this message translates to:
  /// **'Documents'**
  String get iconLabelDocuments;

  /// No description provided for @iconLabelStorage.
  ///
  /// In en, this message translates to:
  /// **'Storage'**
  String get iconLabelStorage;

  /// No description provided for @iconLabelFavorite.
  ///
  /// In en, this message translates to:
  /// **'Favorite'**
  String get iconLabelFavorite;

  /// No description provided for @iconLabelHome.
  ///
  /// In en, this message translates to:
  /// **'Home'**
  String get iconLabelHome;

  /// No description provided for @iconLabelWork.
  ///
  /// In en, this message translates to:
  /// **'Work'**
  String get iconLabelWork;

  /// No description provided for @iconLabelFamily.
  ///
  /// In en, this message translates to:
  /// **'Family'**
  String get iconLabelFamily;

  /// No description provided for @iconLabelDrive.
  ///
  /// In en, this message translates to:
  /// **'Drive'**
  String get iconLabelDrive;

  /// No description provided for @tokenTipCategory.
  ///
  /// In en, this message translates to:
  /// **'File type'**
  String get tokenTipCategory;

  /// No description provided for @tokenTipYear.
  ///
  /// In en, this message translates to:
  /// **'Year'**
  String get tokenTipYear;

  /// No description provided for @tokenTipMonth.
  ///
  /// In en, this message translates to:
  /// **'Month'**
  String get tokenTipMonth;

  /// No description provided for @tokenTipDay.
  ///
  /// In en, this message translates to:
  /// **'Day'**
  String get tokenTipDay;

  /// No description provided for @tokenTipYearMonth.
  ///
  /// In en, this message translates to:
  /// **'Year-Month'**
  String get tokenTipYearMonth;

  /// No description provided for @tokenTipRelDir.
  ///
  /// In en, this message translates to:
  /// **'Original folder'**
  String get tokenTipRelDir;

  /// No description provided for @tokenTipFilename.
  ///
  /// In en, this message translates to:
  /// **'Full filename'**
  String get tokenTipFilename;

  /// No description provided for @tokenTipStem.
  ///
  /// In en, this message translates to:
  /// **'Name without extension'**
  String get tokenTipStem;

  /// No description provided for @tokenTipExt.
  ///
  /// In en, this message translates to:
  /// **'File extension'**
  String get tokenTipExt;

  /// No description provided for @tokenTipPeerName.
  ///
  /// In en, this message translates to:
  /// **'Sender device'**
  String get tokenTipPeerName;

  /// No description provided for @tokenTipPeerId.
  ///
  /// In en, this message translates to:
  /// **'Sender device ID'**
  String get tokenTipPeerId;

  /// No description provided for @tokenTipSyncName.
  ///
  /// In en, this message translates to:
  /// **'Sync name'**
  String get tokenTipSyncName;

  /// No description provided for @tokenTipSyncId.
  ///
  /// In en, this message translates to:
  /// **'Sync ID'**
  String get tokenTipSyncId;

  /// No description provided for @tokenTipDigest.
  ///
  /// In en, this message translates to:
  /// **'Short unique ID'**
  String get tokenTipDigest;

  /// No description provided for @devicesConnectedDirectly.
  ///
  /// In en, this message translates to:
  /// **'Connected directly to {peer}'**
  String devicesConnectedDirectly(String peer);

  /// No description provided for @devicesDeleteAllTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete {peer} and all syncs?'**
  String devicesDeleteAllTitle(String peer);

  /// No description provided for @devicesRemoveTitle.
  ///
  /// In en, this message translates to:
  /// **'Remove {peer}?'**
  String devicesRemoveTitle(String peer);

  /// No description provided for @devicesDeleteAllBody.
  ///
  /// In en, this message translates to:
  /// **'Delete {peer} and its syncs ({incoming} incoming, {sending} sending)?\n\nSaved files are never deleted, and you can pair again later.'**
  String devicesDeleteAllBody(String peer, int incoming, int sending);

  /// No description provided for @devicesRemoveRevokedBody.
  ///
  /// In en, this message translates to:
  /// **'Remove this device from your list? Saved files are never deleted, and you can pair again later.'**
  String get devicesRemoveRevokedBody;

  /// No description provided for @devicesDeleteAllConfirm.
  ///
  /// In en, this message translates to:
  /// **'Delete Device & Syncs'**
  String get devicesDeleteAllConfirm;

  /// No description provided for @devicesRemoveConfirm.
  ///
  /// In en, this message translates to:
  /// **'Remove Device'**
  String get devicesRemoveConfirm;

  /// No description provided for @devicesDeletedSnack.
  ///
  /// In en, this message translates to:
  /// **'Deleted {peer} and all its syncs'**
  String devicesDeletedSnack(String peer);

  /// No description provided for @devicesRemovedSnack.
  ///
  /// In en, this message translates to:
  /// **'Removed {peer}'**
  String devicesRemovedSnack(String peer);

  /// No description provided for @devicesNoneNearby.
  ///
  /// In en, this message translates to:
  /// **'No nearby ORCSync devices found on this network'**
  String get devicesNoneNearby;

  /// No description provided for @devicesFoundNearby.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Found 1 nearby device — checking connection…} other{Found {count} nearby devices — checking connection…}}'**
  String devicesFoundNearby(int count);

  /// No description provided for @devicesAppPrivateSnack.
  ///
  /// In en, this message translates to:
  /// **'Files are in app-private storage. Open this sync to move them to a shared folder.'**
  String get devicesAppPrivateSnack;

  /// No description provided for @devicesSyncUpToDate.
  ///
  /// In en, this message translates to:
  /// **'\"{name}\" is up to date'**
  String devicesSyncUpToDate(String name);

  /// No description provided for @devicesSyncedFiles.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Synced 1 file for \"{name}\"} other{Synced {count} files for \"{name}\"}}'**
  String devicesSyncedFiles(int count, String name);

  /// No description provided for @devicesTrustRemoved.
  ///
  /// In en, this message translates to:
  /// **'Trust removed'**
  String get devicesTrustRemoved;

  /// No description provided for @devicesNoSyncRulesYet.
  ///
  /// In en, this message translates to:
  /// **'No sync rules yet'**
  String get devicesNoSyncRulesYet;

  /// No description provided for @devicesReceivingCount.
  ///
  /// In en, this message translates to:
  /// **'{count} receiving'**
  String devicesReceivingCount(int count);

  /// No description provided for @devicesSendingCount.
  ///
  /// In en, this message translates to:
  /// **'{count} sending'**
  String devicesSendingCount(int count);

  /// No description provided for @devicesEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No paired devices yet'**
  String get devicesEmptyTitle;

  /// No description provided for @devicesEmptySubtitle.
  ///
  /// In en, this message translates to:
  /// **'Pair another phone or computer on your network to share folders.'**
  String get devicesEmptySubtitle;

  /// No description provided for @devicesFindOnNetwork.
  ///
  /// In en, this message translates to:
  /// **'Find on Network'**
  String get devicesFindOnNetwork;

  /// No description provided for @devicesWantsToPair.
  ///
  /// In en, this message translates to:
  /// **'{peer} wants to pair'**
  String devicesWantsToPair(String peer);

  /// No description provided for @devicesPairCode.
  ///
  /// In en, this message translates to:
  /// **'Code: {code}'**
  String devicesPairCode(String code);

  /// No description provided for @devicesSectionTrusted.
  ///
  /// In en, this message translates to:
  /// **'TRUSTED DEVICES'**
  String get devicesSectionTrusted;

  /// No description provided for @devicesSectionNearby.
  ///
  /// In en, this message translates to:
  /// **'NEARBY DEVICES'**
  String get devicesSectionNearby;

  /// No description provided for @devicesConnectDirect.
  ///
  /// In en, this message translates to:
  /// **'Connect Direct'**
  String get devicesConnectDirect;

  /// No description provided for @devicesTrustRevokedNoRules.
  ///
  /// In en, this message translates to:
  /// **'Trust revoked — syncing stopped.'**
  String get devicesTrustRevokedNoRules;

  /// No description provided for @devicesNoActiveRulesWith.
  ///
  /// In en, this message translates to:
  /// **'No active syncs with {peer} yet.'**
  String devicesNoActiveRulesWith(String peer);

  /// No description provided for @devicesDeviceInfo.
  ///
  /// In en, this message translates to:
  /// **'Device Info'**
  String get devicesDeviceInfo;

  /// No description provided for @devicesSendFiles.
  ///
  /// In en, this message translates to:
  /// **'Send Files'**
  String get devicesSendFiles;

  /// No description provided for @devicesShareFolder.
  ///
  /// In en, this message translates to:
  /// **'Share Folder'**
  String get devicesShareFolder;

  /// No description provided for @devicesWaitingApproval.
  ///
  /// In en, this message translates to:
  /// **'Waiting for approval'**
  String get devicesWaitingApproval;

  /// No description provided for @devicesPausedFiles.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Paused • 1 file} other{Paused • {count} files}}'**
  String devicesPausedFiles(int count);

  /// No description provided for @devicesFailedReceived.
  ///
  /// In en, this message translates to:
  /// **'{failed} failed • {committed} received'**
  String devicesFailedReceived(int failed, int committed);

  /// No description provided for @devicesFailedSent.
  ///
  /// In en, this message translates to:
  /// **'{failed} failed • {committed} sent'**
  String devicesFailedSent(int failed, int committed);

  /// No description provided for @devicesFilesReceived.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 file received} other{{count} files received}}'**
  String devicesFilesReceived(int count);

  /// No description provided for @devicesFilesSent.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 file sent} other{{count} files sent}}'**
  String devicesFilesSent(int count);

  /// No description provided for @devicesSwitchPause.
  ///
  /// In en, this message translates to:
  /// **'Pause {name}'**
  String devicesSwitchPause(String name);

  /// No description provided for @devicesSwitchResume.
  ///
  /// In en, this message translates to:
  /// **'Resume {name}'**
  String devicesSwitchResume(String name);

  /// No description provided for @deviceDetailTitle.
  ///
  /// In en, this message translates to:
  /// **'Device'**
  String get deviceDetailTitle;

  /// No description provided for @deviceDetailNotFound.
  ///
  /// In en, this message translates to:
  /// **'Device not found'**
  String get deviceDetailNotFound;

  /// No description provided for @deviceDetailNotFoundSub.
  ///
  /// In en, this message translates to:
  /// **'This device may have been removed.'**
  String get deviceDetailNotFoundSub;

  /// No description provided for @deviceDetailEditAliasTitle.
  ///
  /// In en, this message translates to:
  /// **'Edit Device Name'**
  String get deviceDetailEditAliasTitle;

  /// No description provided for @deviceDetailEditAliasBody.
  ///
  /// In en, this message translates to:
  /// **'Set a local nickname for \"{name}\" on this device (leave blank to reset).'**
  String deviceDetailEditAliasBody(String name);

  /// No description provided for @deviceDetailAliasLabel.
  ///
  /// In en, this message translates to:
  /// **'Nickname'**
  String get deviceDetailAliasLabel;

  /// No description provided for @deviceDetailAliasUpdated.
  ///
  /// In en, this message translates to:
  /// **'Renamed to \"{name}\"'**
  String deviceDetailAliasUpdated(String name);

  /// No description provided for @deviceDetailAliasCleared.
  ///
  /// In en, this message translates to:
  /// **'Nickname cleared — using \"{name}\"'**
  String deviceDetailAliasCleared(String name);

  /// No description provided for @deviceDetailReorgTitle.
  ///
  /// In en, this message translates to:
  /// **'Reorganize Saved Files?'**
  String get deviceDetailReorgTitle;

  /// No description provided for @deviceDetailReorgBody.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 receiving sync uses this device\'s name in its folder layout.} other{{count} receiving syncs use this device\'s name in their folder layout.}}\n\nApply to future files only, or move existing saved files too?'**
  String deviceDetailReorgBody(int count);

  /// No description provided for @deviceDetailFutureOnly.
  ///
  /// In en, this message translates to:
  /// **'Future Files Only'**
  String get deviceDetailFutureOnly;

  /// No description provided for @deviceDetailReorgConfirm.
  ///
  /// In en, this message translates to:
  /// **'Reorganize Saved Files'**
  String get deviceDetailReorgConfirm;

  /// No description provided for @deviceDetailReorgPartial.
  ///
  /// In en, this message translates to:
  /// **'Checking {started} syncs ({failed} failed to start)'**
  String deviceDetailReorgPartial(int started, int failed);

  /// No description provided for @deviceDetailReorgFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not start reorganizing saved files'**
  String get deviceDetailReorgFailed;

  /// No description provided for @deviceDetailReorgStarted.
  ///
  /// In en, this message translates to:
  /// **'Checking saved files for the new name…'**
  String get deviceDetailReorgStarted;

  /// No description provided for @deviceDetailAddressTitle.
  ///
  /// In en, this message translates to:
  /// **'Manual Network Address'**
  String get deviceDetailAddressTitle;

  /// No description provided for @deviceDetailAddressLabel.
  ///
  /// In en, this message translates to:
  /// **'Address (IP:Port)'**
  String get deviceDetailAddressLabel;

  /// No description provided for @deviceDetailAddressUpdated.
  ///
  /// In en, this message translates to:
  /// **'Updated address for {peer}'**
  String deviceDetailAddressUpdated(String peer);

  /// No description provided for @deviceDetailRevokeTitle.
  ///
  /// In en, this message translates to:
  /// **'Revoke trust for {peer}?'**
  String deviceDetailRevokeTitle(String peer);

  /// No description provided for @deviceDetailRevokeBody.
  ///
  /// In en, this message translates to:
  /// **'Syncing stops until you pair again. Saved files are never deleted.'**
  String get deviceDetailRevokeBody;

  /// No description provided for @deviceDetailRevokeButton.
  ///
  /// In en, this message translates to:
  /// **'Revoke Trust'**
  String get deviceDetailRevokeButton;

  /// No description provided for @deviceDetailRevokedSnack.
  ///
  /// In en, this message translates to:
  /// **'Revoked trust for {peer}'**
  String deviceDetailRevokedSnack(String peer);

  /// No description provided for @deviceDetailConnectedDirect.
  ///
  /// In en, this message translates to:
  /// **'Connected via Direct Link'**
  String get deviceDetailConnectedDirect;

  /// No description provided for @deviceDetailConnectedWifi.
  ///
  /// In en, this message translates to:
  /// **'Connected via Wi-Fi'**
  String get deviceDetailConnectedWifi;

  /// No description provided for @deviceDetailCheckingConn.
  ///
  /// In en, this message translates to:
  /// **'Checking connection…'**
  String get deviceDetailCheckingConn;

  /// No description provided for @deviceDetailOfflineStatus.
  ///
  /// In en, this message translates to:
  /// **'Not reachable right now'**
  String get deviceDetailOfflineStatus;

  /// No description provided for @deviceDetailRevokedStatus.
  ///
  /// In en, this message translates to:
  /// **'Revoked • Connections blocked'**
  String get deviceDetailRevokedStatus;

  /// No description provided for @deviceDetailSectionIdentity.
  ///
  /// In en, this message translates to:
  /// **'Identity'**
  String get deviceDetailSectionIdentity;

  /// No description provided for @deviceDetailOriginalName.
  ///
  /// In en, this message translates to:
  /// **'Device name: {name}'**
  String deviceDetailOriginalName(String name);

  /// No description provided for @deviceDetailEditNickname.
  ///
  /// In en, this message translates to:
  /// **'Edit Nickname'**
  String get deviceDetailEditNickname;

  /// No description provided for @deviceDetailSetNickname.
  ///
  /// In en, this message translates to:
  /// **'Set Nickname'**
  String get deviceDetailSetNickname;

  /// No description provided for @deviceDetailClearNickname.
  ///
  /// In en, this message translates to:
  /// **'Clear Nickname'**
  String get deviceDetailClearNickname;

  /// No description provided for @deviceDetailPairedAt.
  ///
  /// In en, this message translates to:
  /// **'Paired: {date}'**
  String deviceDetailPairedAt(String date);

  /// No description provided for @deviceDetailSectionConnectivity.
  ///
  /// In en, this message translates to:
  /// **'Connection'**
  String get deviceDetailSectionConnectivity;

  /// No description provided for @deviceDetailNoAddress.
  ///
  /// In en, this message translates to:
  /// **'No address saved'**
  String get deviceDetailNoAddress;

  /// No description provided for @deviceDetailFreeStorage.
  ///
  /// In en, this message translates to:
  /// **'{size} free storage'**
  String deviceDetailFreeStorage(String size);

  /// No description provided for @deviceDetailFirewallWarn.
  ///
  /// In en, this message translates to:
  /// **'Found on Wi-Fi ({endpoint}), but couldn\'t connect. Check firewall settings on {peer}.'**
  String deviceDetailFirewallWarn(String endpoint, String peer);

  /// No description provided for @deviceDetailLocalNetwork.
  ///
  /// In en, this message translates to:
  /// **'local network'**
  String get deviceDetailLocalNetwork;

  /// No description provided for @deviceDetailCheckNow.
  ///
  /// In en, this message translates to:
  /// **'Check Now'**
  String get deviceDetailCheckNow;

  /// No description provided for @deviceDetailEditAddress.
  ///
  /// In en, this message translates to:
  /// **'Manual Address'**
  String get deviceDetailEditAddress;

  /// No description provided for @deviceDetailHostDirect.
  ///
  /// In en, this message translates to:
  /// **'Host Direct Link'**
  String get deviceDetailHostDirect;

  /// No description provided for @deviceDetailScanDirect.
  ///
  /// In en, this message translates to:
  /// **'Scan Direct QR'**
  String get deviceDetailScanDirect;

  /// No description provided for @deviceDetailSectionFolders.
  ///
  /// In en, this message translates to:
  /// **'Folders Synced with {peer}'**
  String deviceDetailSectionFolders(String peer);

  /// No description provided for @deviceDetailNoFolders.
  ///
  /// In en, this message translates to:
  /// **'No synced folders with {peer} yet.'**
  String deviceDetailNoFolders(String peer);

  /// No description provided for @deviceDetailSendOnceTo.
  ///
  /// In en, this message translates to:
  /// **'Send Files Once to {peer}'**
  String deviceDetailSendOnceTo(String peer);

  /// No description provided for @deviceDetailShareWith.
  ///
  /// In en, this message translates to:
  /// **'Share Folder with {peer}'**
  String deviceDetailShareWith(String peer);

  /// No description provided for @deviceDetailSectionTrust.
  ///
  /// In en, this message translates to:
  /// **'Trust & Security'**
  String get deviceDetailSectionTrust;

  /// No description provided for @deviceDetailRevokedCardTitle.
  ///
  /// In en, this message translates to:
  /// **'Revoked Device'**
  String get deviceDetailRevokedCardTitle;

  /// No description provided for @deviceDetailRevokeCardTitle.
  ///
  /// In en, this message translates to:
  /// **'Revoke Device Trust'**
  String get deviceDetailRevokeCardTitle;

  /// No description provided for @deviceDetailRevokedCardBody.
  ///
  /// In en, this message translates to:
  /// **'Remove this device and its syncs. Saved files are never deleted.'**
  String get deviceDetailRevokedCardBody;

  /// No description provided for @deviceDetailRevokeCardBody.
  ///
  /// In en, this message translates to:
  /// **'Stops all syncs with this device. Saved files are never deleted.'**
  String get deviceDetailRevokeCardBody;

  /// No description provided for @deviceDetailRuleSubtitle.
  ///
  /// In en, this message translates to:
  /// **'{state} • {files}'**
  String deviceDetailRuleSubtitle(String state, String files);

  /// No description provided for @pairTitle.
  ///
  /// In en, this message translates to:
  /// **'Pair Device'**
  String get pairTitle;

  /// No description provided for @pairPairedWith.
  ///
  /// In en, this message translates to:
  /// **'Paired with {peer}!'**
  String pairPairedWith(String peer);

  /// No description provided for @pairDeclinedFrom.
  ///
  /// In en, this message translates to:
  /// **'Declined pairing from {peer}'**
  String pairDeclinedFrom(String peer);

  /// No description provided for @pairDirectAndroidOnly.
  ///
  /// In en, this message translates to:
  /// **'Direct Link QR codes only work on Android.'**
  String get pairDirectAndroidOnly;

  /// No description provided for @pairOwnCodeError.
  ///
  /// In en, this message translates to:
  /// **'That\'s this device\'s code. Scan or paste the other device\'s code.'**
  String get pairOwnCodeError;

  /// No description provided for @pairInvalidCode.
  ///
  /// In en, this message translates to:
  /// **'Not a valid invite code.'**
  String get pairInvalidCode;

  /// No description provided for @pairConnectedDirect.
  ///
  /// In en, this message translates to:
  /// **'Connected directly to {peer}!'**
  String pairConnectedDirect(String peer);

  /// No description provided for @pairDirectWarning.
  ///
  /// In en, this message translates to:
  /// **'Paired with {peer}, but Direct Link failed: {warning}'**
  String pairDirectWarning(String peer, String warning);

  /// No description provided for @pairPairedAndDirect.
  ///
  /// In en, this message translates to:
  /// **'Paired & connected directly to {peer}!'**
  String pairPairedAndDirect(String peer);

  /// No description provided for @pairPeerDeclined.
  ///
  /// In en, this message translates to:
  /// **'{peer} declined pairing'**
  String pairPeerDeclined(String peer);

  /// No description provided for @pairSessionExpired.
  ///
  /// In en, this message translates to:
  /// **'Pairing code expired. Try again.'**
  String get pairSessionExpired;

  /// No description provided for @pairClipboardEmpty.
  ///
  /// In en, this message translates to:
  /// **'Clipboard is empty'**
  String get pairClipboardEmpty;

  /// No description provided for @pairScannerUnavailable.
  ///
  /// In en, this message translates to:
  /// **'Camera scanner unavailable. Paste the invite code below instead.'**
  String get pairScannerUnavailable;

  /// No description provided for @pairConfirmCode.
  ///
  /// In en, this message translates to:
  /// **'Check that this 6-digit code matches on {peer}:'**
  String pairConfirmCode(String peer);

  /// No description provided for @pairScannedQrCode.
  ///
  /// In en, this message translates to:
  /// **'Scanned your QR code. Security code:'**
  String get pairScannedQrCode;

  /// No description provided for @pairCodesMatchTrust.
  ///
  /// In en, this message translates to:
  /// **'Codes Match — Trust'**
  String get pairCodesMatchTrust;

  /// No description provided for @pairTrustDevice.
  ///
  /// In en, this message translates to:
  /// **'Trust Device'**
  String get pairTrustDevice;

  /// No description provided for @pairTabShowQr.
  ///
  /// In en, this message translates to:
  /// **'Show My QR'**
  String get pairTabShowQr;

  /// No description provided for @pairTabAddDevice.
  ///
  /// In en, this message translates to:
  /// **'Add Device'**
  String get pairTabAddDevice;

  /// No description provided for @pairPreparingTitle.
  ///
  /// In en, this message translates to:
  /// **'Preparing device code…'**
  String get pairPreparingTitle;

  /// No description provided for @pairPreparingSub.
  ///
  /// In en, this message translates to:
  /// **'Starting network service…'**
  String get pairPreparingSub;

  /// No description provided for @pairQrCaption.
  ///
  /// In en, this message translates to:
  /// **'Scan on your other device, then tap Trust here'**
  String get pairQrCaption;

  /// No description provided for @pairQrCaptionSimple.
  ///
  /// In en, this message translates to:
  /// **'Scan or paste on your other device'**
  String get pairQrCaptionSimple;

  /// No description provided for @pairMySecurityCode.
  ///
  /// In en, this message translates to:
  /// **'My Security Code'**
  String get pairMySecurityCode;

  /// No description provided for @pairInviteCopied.
  ///
  /// In en, this message translates to:
  /// **'Invite code copied'**
  String get pairInviteCopied;

  /// No description provided for @pairCopyInvite.
  ///
  /// In en, this message translates to:
  /// **'Copy Invite Code'**
  String get pairCopyInvite;

  /// No description provided for @pairRefreshQrTooltip.
  ///
  /// In en, this message translates to:
  /// **'Refresh QR code'**
  String get pairRefreshQrTooltip;

  /// No description provided for @pairQrHelper.
  ///
  /// In en, this message translates to:
  /// **'Once scanned, a Trust prompt appears at the top of this screen.'**
  String get pairQrHelper;

  /// No description provided for @pairSuccessBanner.
  ///
  /// In en, this message translates to:
  /// **'Paired with {peer}! You can start syncing right away.'**
  String pairSuccessBanner(String peer);

  /// No description provided for @pairVerifyWith.
  ///
  /// In en, this message translates to:
  /// **'Verify Code with {peer}'**
  String pairVerifyWith(String peer);

  /// No description provided for @pairWaitingForTrust.
  ///
  /// In en, this message translates to:
  /// **'Waiting for {peer} to tap Trust…'**
  String pairWaitingForTrust(String peer);

  /// No description provided for @pairVerifyBothScreens.
  ///
  /// In en, this message translates to:
  /// **'Make sure both screens show this code:'**
  String get pairVerifyBothScreens;

  /// No description provided for @pairScanQrButton.
  ///
  /// In en, this message translates to:
  /// **'Scan QR Code'**
  String get pairScanQrButton;

  /// No description provided for @pairNearbyTitle.
  ///
  /// In en, this message translates to:
  /// **'Nearby on Wi-Fi'**
  String get pairNearbyTitle;

  /// No description provided for @pairNoNearby.
  ///
  /// In en, this message translates to:
  /// **'No nearby devices found on Wi-Fi. Tap Scan, or use a QR or invite code.'**
  String get pairNoNearby;

  /// No description provided for @pairPasteSectionTitle.
  ///
  /// In en, this message translates to:
  /// **'Paste Invite Code'**
  String get pairPasteSectionTitle;

  /// No description provided for @pairPasteHint.
  ///
  /// In en, this message translates to:
  /// **'Paste invite code here'**
  String get pairPasteHint;

  /// No description provided for @pairVerifyIdentityTitle.
  ///
  /// In en, this message translates to:
  /// **'Verify Device'**
  String get pairVerifyIdentityTitle;

  /// No description provided for @pairNoAddress.
  ///
  /// In en, this message translates to:
  /// **'No address'**
  String get pairNoAddress;

  /// No description provided for @pairCheckMatchesOn.
  ///
  /// In en, this message translates to:
  /// **'Check this matches on {peer}'**
  String pairCheckMatchesOn(String peer);

  /// No description provided for @directLinkActiveSnack.
  ///
  /// In en, this message translates to:
  /// **'Direct Link active — ready for another phone'**
  String get directLinkActiveSnack;

  /// No description provided for @directLinkEndedSnack.
  ///
  /// In en, this message translates to:
  /// **'Direct Link ended'**
  String get directLinkEndedSnack;

  /// No description provided for @directLinkPairedSnack.
  ///
  /// In en, this message translates to:
  /// **'Paired with {peer} over Direct Link!'**
  String directLinkPairedSnack(String peer);

  /// No description provided for @directLinkConnectedSnack.
  ///
  /// In en, this message translates to:
  /// **'Connected to {peer}'**
  String directLinkConnectedSnack(String peer);

  /// No description provided for @directLinkInvalidQr.
  ///
  /// In en, this message translates to:
  /// **'Not a Direct Link QR code. Scan the QR under Host Direct Link on the other phone.'**
  String get directLinkInvalidQr;

  /// No description provided for @directLinkSetupFailed.
  ///
  /// In en, this message translates to:
  /// **'Paired with {peer}, but Direct Link setup failed: {warning}'**
  String directLinkSetupFailed(String peer, String warning);

  /// No description provided for @directLinkQrExpired.
  ///
  /// In en, this message translates to:
  /// **'QR code expired. Refresh it on the other phone and try again.'**
  String get directLinkQrExpired;

  /// No description provided for @directLinkTabHost.
  ///
  /// In en, this message translates to:
  /// **'Host Direct Link'**
  String get directLinkTabHost;

  /// No description provided for @directLinkTabJoin.
  ///
  /// In en, this message translates to:
  /// **'Join / Reconnect'**
  String get directLinkTabJoin;

  /// No description provided for @directLinkIntroTitle.
  ///
  /// In en, this message translates to:
  /// **'Sync phone-to-phone without Wi-Fi'**
  String get directLinkIntroTitle;

  /// No description provided for @directLinkIntroBody.
  ///
  /// In en, this message translates to:
  /// **'Start a private phone-to-phone link. Paired phones reconnect in 1 tap; new phones scan the QR once.'**
  String get directLinkIntroBody;

  /// No description provided for @directLinkStarting.
  ///
  /// In en, this message translates to:
  /// **'Starting Direct Link…'**
  String get directLinkStarting;

  /// No description provided for @directLinkStart.
  ///
  /// In en, this message translates to:
  /// **'Start Direct Link'**
  String get directLinkStart;

  /// No description provided for @directLinkConnectedPeer.
  ///
  /// In en, this message translates to:
  /// **'Connected • {peer}'**
  String directLinkConnectedPeer(String peer);

  /// No description provided for @directLinkConnectedCount.
  ///
  /// In en, this message translates to:
  /// **'Connected • {devices}'**
  String directLinkConnectedCount(String devices);

  /// No description provided for @directLinkWaiting.
  ///
  /// In en, this message translates to:
  /// **'Direct Link active • Waiting for a phone…'**
  String get directLinkWaiting;

  /// No description provided for @directLinkIdleNote.
  ///
  /// In en, this message translates to:
  /// **'{ssid} • Auto-ends after 10 min idle'**
  String directLinkIdleNote(String ssid);

  /// No description provided for @directLinkNewDeviceQr.
  ///
  /// In en, this message translates to:
  /// **'New device? Scan this QR'**
  String get directLinkNewDeviceQr;

  /// No description provided for @directLinkPairedTapHint.
  ///
  /// In en, this message translates to:
  /// **'Paired phones can tap Connect Direct without scanning.'**
  String get directLinkPairedTapHint;

  /// No description provided for @directLinkRefreshQr.
  ///
  /// In en, this message translates to:
  /// **'Refresh QR'**
  String get directLinkRefreshQr;

  /// No description provided for @directLinkEndButton.
  ///
  /// In en, this message translates to:
  /// **'End Direct Link'**
  String get directLinkEndButton;

  /// No description provided for @directLinkConnectedTo.
  ///
  /// In en, this message translates to:
  /// **'Connected to {peer}'**
  String directLinkConnectedTo(String peer);

  /// No description provided for @directLinkHostFallback.
  ///
  /// In en, this message translates to:
  /// **'Host'**
  String get directLinkHostFallback;

  /// No description provided for @directLinkReadyHint.
  ///
  /// In en, this message translates to:
  /// **'You can now switch to Feed or Folders to sync files.'**
  String get directLinkReadyHint;

  /// No description provided for @directLinkQuickReconnect.
  ///
  /// In en, this message translates to:
  /// **'1-Tap Direct Reconnect'**
  String get directLinkQuickReconnect;

  /// No description provided for @directLinkReconnectHint.
  ///
  /// In en, this message translates to:
  /// **'Start Host Direct Link on the other phone, then tap Connect Direct.'**
  String get directLinkReconnectHint;

  /// No description provided for @directLinkScanTitle.
  ///
  /// In en, this message translates to:
  /// **'Scan Direct Link QR'**
  String get directLinkScanTitle;

  /// No description provided for @directLinkOrJoinQr.
  ///
  /// In en, this message translates to:
  /// **'Or join a new device via QR'**
  String get directLinkOrJoinQr;

  /// No description provided for @directLinkScanBody.
  ///
  /// In en, this message translates to:
  /// **'Scan the QR under Host Direct Link on the other phone to connect or pair.'**
  String get directLinkScanBody;

  /// No description provided for @directLinkScanButton.
  ///
  /// In en, this message translates to:
  /// **'Scan Direct Link QR'**
  String get directLinkScanButton;

  /// No description provided for @directLinkHideManual.
  ///
  /// In en, this message translates to:
  /// **'Hide Manual Entry'**
  String get directLinkHideManual;

  /// No description provided for @directLinkShowManual.
  ///
  /// In en, this message translates to:
  /// **'Enter Code Manually'**
  String get directLinkShowManual;

  /// No description provided for @directLinkCodeLabel.
  ///
  /// In en, this message translates to:
  /// **'Direct Link Code'**
  String get directLinkCodeLabel;

  /// No description provided for @directLinkCodeHint.
  ///
  /// In en, this message translates to:
  /// **'Paste direct link code'**
  String get directLinkCodeHint;

  /// No description provided for @directLinkJoinWithCode.
  ///
  /// In en, this message translates to:
  /// **'Join with Code'**
  String get directLinkJoinWithCode;

  /// No description provided for @syncSyncedWithBytes.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Synced 1 file ({bytes})} other{Synced {count} files ({bytes})}}'**
  String syncSyncedWithBytes(int count, String bytes);

  /// No description provided for @syncSyncedCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Synced 1 file} other{Synced {count} files}}'**
  String syncSyncedCount(int count);

  /// No description provided for @syncDeclinedSnack.
  ///
  /// In en, this message translates to:
  /// **'Declined \"{name}\"'**
  String syncDeclinedSnack(String name);

  /// No description provided for @syncMissingCleared.
  ///
  /// In en, this message translates to:
  /// **'Missing files dismissed.'**
  String get syncMissingCleared;

  /// No description provided for @syncNoticeDismissed.
  ///
  /// In en, this message translates to:
  /// **'Notice dismissed.'**
  String get syncNoticeDismissed;

  /// No description provided for @syncRequestedMissing.
  ///
  /// In en, this message translates to:
  /// **'Requested missing files from {peer}'**
  String syncRequestedMissing(String peer);

  /// No description provided for @syncFilterAll.
  ///
  /// In en, this message translates to:
  /// **'All Activity'**
  String get syncFilterAll;

  /// No description provided for @syncFilterAttention.
  ///
  /// In en, this message translates to:
  /// **'Needs Attention ({count})'**
  String syncFilterAttention(int count);

  /// No description provided for @syncTransferFallback.
  ///
  /// In en, this message translates to:
  /// **'Sync Transfer'**
  String get syncTransferFallback;

  /// No description provided for @syncWantsToShare.
  ///
  /// In en, this message translates to:
  /// **'{peer} wants to share \"{name}\"'**
  String syncWantsToShare(String peer, String name);

  /// No description provided for @syncMovingFilesSnack.
  ///
  /// In en, this message translates to:
  /// **'Moving saved files to the new location…'**
  String get syncMovingFilesSnack;

  /// No description provided for @syncLoadEarlier.
  ///
  /// In en, this message translates to:
  /// **'Load earlier activity'**
  String get syncLoadEarlier;

  /// No description provided for @syncEmptyAttentionTitle.
  ///
  /// In en, this message translates to:
  /// **'Nothing needs attention'**
  String get syncEmptyAttentionTitle;

  /// No description provided for @syncEmptyActivityTitle.
  ///
  /// In en, this message translates to:
  /// **'No sync activity yet'**
  String get syncEmptyActivityTitle;

  /// No description provided for @syncEmptyAttentionSub.
  ///
  /// In en, this message translates to:
  /// **'Everything is up to date.'**
  String get syncEmptyAttentionSub;

  /// No description provided for @syncEmptyNoPeersSub.
  ///
  /// In en, this message translates to:
  /// **'Pair another device on your network first, then choose a folder to share.'**
  String get syncEmptyNoPeersSub;

  /// No description provided for @syncEmptyNoRulesSub.
  ///
  /// In en, this message translates to:
  /// **'Create a sync to start sharing files directly between your devices.'**
  String get syncEmptyNoRulesSub;

  /// No description provided for @syncShowAllActivity.
  ///
  /// In en, this message translates to:
  /// **'Show All Activity'**
  String get syncShowAllActivity;

  /// No description provided for @syncPairADevice.
  ///
  /// In en, this message translates to:
  /// **'Pair a Device'**
  String get syncPairADevice;

  /// No description provided for @syncCreateFirst.
  ///
  /// In en, this message translates to:
  /// **'Create Your First Sync'**
  String get syncCreateFirst;

  /// No description provided for @foldersMovingSnack.
  ///
  /// In en, this message translates to:
  /// **'Moving \"{name}\" to {path}…'**
  String foldersMovingSnack(String name, String path);

  /// No description provided for @foldersAppPrivateTitle.
  ///
  /// In en, this message translates to:
  /// **'Saved in App-Private Storage'**
  String get foldersAppPrivateTitle;

  /// No description provided for @foldersAppPrivateBody.
  ///
  /// In en, this message translates to:
  /// **'File managers can\'t browse app-private storage. Move this sync to a shared folder (such as Download/ORCSync) to open your files directly.'**
  String get foldersAppPrivateBody;

  /// No description provided for @foldersUpToDateDevices.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Folder is up to date on 1 device} other{Folder is up to date across {count} devices}}'**
  String foldersUpToDateDevices(int count);

  /// No description provided for @foldersSyncedDevices.
  ///
  /// In en, this message translates to:
  /// **'Synced {files} across {devices}'**
  String foldersSyncedDevices(String files, String devices);

  /// No description provided for @foldersMixedFilters.
  ///
  /// In en, this message translates to:
  /// **'Mixed file filters'**
  String get foldersMixedFilters;

  /// No description provided for @foldersFilterAll.
  ///
  /// In en, this message translates to:
  /// **'All ({count})'**
  String foldersFilterAll(int count);

  /// No description provided for @foldersFilterReceiving.
  ///
  /// In en, this message translates to:
  /// **'Receiving ({count})'**
  String foldersFilterReceiving(int count);

  /// No description provided for @foldersFilterSending.
  ///
  /// In en, this message translates to:
  /// **'Sending ({count})'**
  String foldersFilterSending(int count);

  /// No description provided for @foldersEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No synced folders yet'**
  String get foldersEmptyTitle;

  /// No description provided for @foldersEmptySub.
  ///
  /// In en, this message translates to:
  /// **'Share a folder or accept one from a paired device.'**
  String get foldersEmptySub;

  /// No description provided for @foldersFailedSynced.
  ///
  /// In en, this message translates to:
  /// **'{failed} failed • {committed} synced'**
  String foldersFailedSynced(int failed, int committed);

  /// No description provided for @foldersFilesSynced.
  ///
  /// In en, this message translates to:
  /// **'{files} synced'**
  String foldersFilesSynced(String files);

  /// No description provided for @foldersViewDevice.
  ///
  /// In en, this message translates to:
  /// **'View {peer}'**
  String foldersViewDevice(String peer);

  /// No description provided for @foldersAppPrivatePill.
  ///
  /// In en, this message translates to:
  /// **'App-private storage'**
  String get foldersAppPrivatePill;

  /// No description provided for @foldersMissingLocalPill.
  ///
  /// In en, this message translates to:
  /// **'{count} files not found locally'**
  String foldersMissingLocalPill(int count);

  /// No description provided for @foldersOutOfSyncPill.
  ///
  /// In en, this message translates to:
  /// **'Out of sync'**
  String get foldersOutOfSyncPill;

  /// No description provided for @wizardAddFolderTitle.
  ///
  /// In en, this message translates to:
  /// **'Add Folder'**
  String get wizardAddFolderTitle;

  /// No description provided for @wizardFolderLabel.
  ///
  /// In en, this message translates to:
  /// **'Label'**
  String get wizardFolderLabel;

  /// No description provided for @wizardDefaultFolderLabel.
  ///
  /// In en, this message translates to:
  /// **'Photos'**
  String get wizardDefaultFolderLabel;

  /// No description provided for @wizardFolderPath.
  ///
  /// In en, this message translates to:
  /// **'Folder path'**
  String get wizardFolderPath;

  /// No description provided for @wizardAddFileTitle.
  ///
  /// In en, this message translates to:
  /// **'Add File'**
  String get wizardAddFileTitle;

  /// No description provided for @wizardFilePath.
  ///
  /// In en, this message translates to:
  /// **'File path'**
  String get wizardFilePath;

  /// No description provided for @wizardSentOneTime.
  ///
  /// In en, this message translates to:
  /// **'Sent \"{title}\" to {peer}'**
  String wizardSentOneTime(String title, String peer);

  /// No description provided for @wizardSavedOneTimeOffline.
  ///
  /// In en, this message translates to:
  /// **'Saved transfer \"{title}\", but {peer} couldn\'t be reached ({detail})'**
  String wizardSavedOneTimeOffline(String title, String peer, String detail);

  /// No description provided for @wizardSentInvite.
  ///
  /// In en, this message translates to:
  /// **'Sent sync invite \"{title}\" to {peer}'**
  String wizardSentInvite(String title, String peer);

  /// No description provided for @wizardSavedSyncOffline.
  ///
  /// In en, this message translates to:
  /// **'Saved sync \"{title}\", but {peer} couldn\'t be reached ({detail})'**
  String wizardSavedSyncOffline(String title, String peer, String detail);

  /// No description provided for @wizardTitleOneTime.
  ///
  /// In en, this message translates to:
  /// **'Send Files Once'**
  String get wizardTitleOneTime;

  /// No description provided for @wizardTitleContinuous.
  ///
  /// In en, this message translates to:
  /// **'New Sync'**
  String get wizardTitleContinuous;

  /// No description provided for @wizardModeContinuous.
  ///
  /// In en, this message translates to:
  /// **'Send From'**
  String get wizardModeContinuous;

  /// No description provided for @wizardModeOneTime.
  ///
  /// In en, this message translates to:
  /// **'Send Once'**
  String get wizardModeOneTime;

  /// No description provided for @wizardModeOneTimeHint.
  ///
  /// In en, this message translates to:
  /// **'Send selected files once.'**
  String get wizardModeOneTimeHint;

  /// No description provided for @wizardModeContinuousHint.
  ///
  /// In en, this message translates to:
  /// **'Continuously send new files from a folder.'**
  String get wizardModeContinuousHint;

  /// No description provided for @wizardSectionDevice.
  ///
  /// In en, this message translates to:
  /// **'Send to device'**
  String get wizardSectionDevice;

  /// No description provided for @wizardNoPeersSub.
  ///
  /// In en, this message translates to:
  /// **'Pair a device first.'**
  String get wizardNoPeersSub;

  /// No description provided for @wizardSectionFiles.
  ///
  /// In en, this message translates to:
  /// **'Files to send'**
  String get wizardSectionFiles;

  /// No description provided for @wizardChooseFiles.
  ///
  /// In en, this message translates to:
  /// **'Choose Files'**
  String get wizardChooseFiles;

  /// No description provided for @wizardAddMore.
  ///
  /// In en, this message translates to:
  /// **'Add More'**
  String get wizardAddMore;

  /// No description provided for @wizardNoFilesTitle.
  ///
  /// In en, this message translates to:
  /// **'No files selected yet'**
  String get wizardNoFilesTitle;

  /// No description provided for @wizardNoFilesSub.
  ///
  /// In en, this message translates to:
  /// **'Pick files from this device to send.'**
  String get wizardNoFilesSub;

  /// No description provided for @wizardRemoveFile.
  ///
  /// In en, this message translates to:
  /// **'Remove file'**
  String get wizardRemoveFile;

  /// No description provided for @wizardFilesSelected.
  ///
  /// In en, this message translates to:
  /// **'{files} selected'**
  String wizardFilesSelected(String files);

  /// No description provided for @wizardSectionTransferName.
  ///
  /// In en, this message translates to:
  /// **'Transfer name (optional)'**
  String get wizardSectionTransferName;

  /// No description provided for @wizardTransferNameLabel.
  ///
  /// In en, this message translates to:
  /// **'Transfer name'**
  String get wizardTransferNameLabel;

  /// No description provided for @wizardTransferNameHint.
  ///
  /// In en, this message translates to:
  /// **'e.g. Demo Slides'**
  String get wizardTransferNameHint;

  /// No description provided for @wizardSectionFolder.
  ///
  /// In en, this message translates to:
  /// **'Send from folder'**
  String get wizardSectionFolder;

  /// No description provided for @wizardPickFolder.
  ///
  /// In en, this message translates to:
  /// **'Pick Folder'**
  String get wizardPickFolder;

  /// No description provided for @wizardNoFoldersTitle.
  ///
  /// In en, this message translates to:
  /// **'No folders added yet'**
  String get wizardNoFoldersTitle;

  /// No description provided for @wizardNoFoldersSub.
  ///
  /// In en, this message translates to:
  /// **'Pick a folder from this device to share.'**
  String get wizardNoFoldersSub;

  /// No description provided for @wizardSectionSyncName.
  ///
  /// In en, this message translates to:
  /// **'Sync name'**
  String get wizardSectionSyncName;

  /// No description provided for @wizardSyncNameHint.
  ///
  /// In en, this message translates to:
  /// **'e.g. Camera Roll'**
  String get wizardSyncNameHint;

  /// No description provided for @wizardSectionWhichFiles.
  ///
  /// In en, this message translates to:
  /// **'Which files'**
  String get wizardSectionWhichFiles;

  /// No description provided for @wizardCustomExtLabel.
  ///
  /// In en, this message translates to:
  /// **'Custom file extensions (optional)'**
  String get wizardCustomExtLabel;

  /// No description provided for @wizardCustomExtHint.
  ///
  /// In en, this message translates to:
  /// **'Leave empty for all files, or e.g. jpg, png, mp4'**
  String get wizardCustomExtHint;

  /// No description provided for @wizardSectionStartingPoint.
  ///
  /// In en, this message translates to:
  /// **'Starting point'**
  String get wizardSectionStartingPoint;

  /// No description provided for @wizardIncludeExisting.
  ///
  /// In en, this message translates to:
  /// **'Existing & new'**
  String get wizardIncludeExisting;

  /// No description provided for @wizardNewOnly.
  ///
  /// In en, this message translates to:
  /// **'New files only'**
  String get wizardNewOnly;

  /// No description provided for @wizardWhenRenamed.
  ///
  /// In en, this message translates to:
  /// **'When a file is renamed'**
  String get wizardWhenRenamed;

  /// No description provided for @wizardRenameUpdate.
  ///
  /// In en, this message translates to:
  /// **'Rename'**
  String get wizardRenameUpdate;

  /// No description provided for @wizardRenameCopy.
  ///
  /// In en, this message translates to:
  /// **'Save copy'**
  String get wizardRenameCopy;

  /// No description provided for @wizardRenameKeep.
  ///
  /// In en, this message translates to:
  /// **'Keep old name'**
  String get wizardRenameKeep;

  /// No description provided for @wizardRenameSummaryUpdate.
  ///
  /// In en, this message translates to:
  /// **'Rename saved file'**
  String get wizardRenameSummaryUpdate;

  /// No description provided for @wizardRenameSummaryCopy.
  ///
  /// In en, this message translates to:
  /// **'Save renamed as copy'**
  String get wizardRenameSummaryCopy;

  /// No description provided for @wizardRenameSummaryKeep.
  ///
  /// In en, this message translates to:
  /// **'Keep original name'**
  String get wizardRenameSummaryKeep;

  /// No description provided for @wizardExpiresIn.
  ///
  /// In en, this message translates to:
  /// **'Invite expires in'**
  String get wizardExpiresIn;

  /// No description provided for @wizardExpires24h.
  ///
  /// In en, this message translates to:
  /// **'24 hours'**
  String get wizardExpires24h;

  /// No description provided for @wizardExpires7d.
  ///
  /// In en, this message translates to:
  /// **'7 days'**
  String get wizardExpires7d;

  /// No description provided for @wizardExpires30d.
  ///
  /// In en, this message translates to:
  /// **'30 days'**
  String get wizardExpires30d;

  /// No description provided for @wizardSendInvite.
  ///
  /// In en, this message translates to:
  /// **'Send Invite'**
  String get wizardSendInvite;

  /// No description provided for @approveDestPathTitle.
  ///
  /// In en, this message translates to:
  /// **'Destination Folder Path'**
  String get approveDestPathTitle;

  /// No description provided for @approveDestPathLabel.
  ///
  /// In en, this message translates to:
  /// **'Destination folder path'**
  String get approveDestPathLabel;

  /// No description provided for @approveUseFolder.
  ///
  /// In en, this message translates to:
  /// **'Use Folder'**
  String get approveUseFolder;

  /// No description provided for @approveSavedPreset.
  ///
  /// In en, this message translates to:
  /// **'Saved preset \"{name}\"'**
  String approveSavedPreset(String name);

  /// No description provided for @approveChooseFolderFirst.
  ///
  /// In en, this message translates to:
  /// **'Choose a destination folder on this device first.'**
  String get approveChooseFolderFirst;

  /// No description provided for @approveAccepted.
  ///
  /// In en, this message translates to:
  /// **'Accepted \"{name}\".'**
  String approveAccepted(String name);

  /// No description provided for @approveAcceptedDefaultWarn.
  ///
  /// In en, this message translates to:
  /// **'Accepted \"{name}\", but could not save default folder ({warning})'**
  String approveAcceptedDefaultWarn(String name, String warning);

  /// No description provided for @approveDeclined.
  ///
  /// In en, this message translates to:
  /// **'Declined sync request'**
  String get approveDeclined;

  /// No description provided for @approveNoFolderSelected.
  ///
  /// In en, this message translates to:
  /// **'No folder selected yet'**
  String get approveNoFolderSelected;

  /// No description provided for @approveTitleOneTime.
  ///
  /// In en, this message translates to:
  /// **'Incoming One-Time Transfer'**
  String get approveTitleOneTime;

  /// No description provided for @approveTitleContinuous.
  ///
  /// In en, this message translates to:
  /// **'Review Incoming Share'**
  String get approveTitleContinuous;

  /// No description provided for @approveAcceptReceive.
  ///
  /// In en, this message translates to:
  /// **'Accept & Receive'**
  String get approveAcceptReceive;

  /// No description provided for @approveAcceptStart.
  ///
  /// In en, this message translates to:
  /// **'Accept & Start'**
  String get approveAcceptStart;

  /// No description provided for @approveSentOnceBy.
  ///
  /// In en, this message translates to:
  /// **'Sent once by {peer}'**
  String approveSentOnceBy(String peer);

  /// No description provided for @approveSharedBy.
  ///
  /// In en, this message translates to:
  /// **'Shared by {peer}'**
  String approveSharedBy(String peer);

  /// No description provided for @approveAutoCompletes.
  ///
  /// In en, this message translates to:
  /// **'Auto-completes once received'**
  String get approveAutoCompletes;

  /// No description provided for @approveExistingAndNew.
  ///
  /// In en, this message translates to:
  /// **'Existing & new files'**
  String get approveExistingAndNew;

  /// No description provided for @contractDestDialogTitle.
  ///
  /// In en, this message translates to:
  /// **'Destination Folder'**
  String get contractDestDialogTitle;

  /// No description provided for @contractDestDialogLabel.
  ///
  /// In en, this message translates to:
  /// **'Destination folder (leave empty for default)'**
  String get contractDestDialogLabel;

  /// No description provided for @contractEditAliasTitle.
  ///
  /// In en, this message translates to:
  /// **'Rename Sync'**
  String get contractEditAliasTitle;

  /// No description provided for @contractEditAliasBody.
  ///
  /// In en, this message translates to:
  /// **'Set a local name for \"{name}\" (leave blank to reset).'**
  String contractEditAliasBody(String name);

  /// No description provided for @contractAliasLabel.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get contractAliasLabel;

  /// No description provided for @contractRenamedSnack.
  ///
  /// In en, this message translates to:
  /// **'Renamed to \"{name}\"'**
  String contractRenamedSnack(String name);

  /// No description provided for @contractAliasCleared.
  ///
  /// In en, this message translates to:
  /// **'Reset name to \"{name}\"'**
  String contractAliasCleared(String name);

  /// No description provided for @contractStopTitle.
  ///
  /// In en, this message translates to:
  /// **'Stop this sync permanently?'**
  String get contractStopTitle;

  /// No description provided for @contractStopBody.
  ///
  /// In en, this message translates to:
  /// **'This stops syncing on both devices permanently. Saved files are never deleted.'**
  String get contractStopBody;

  /// No description provided for @contractStopButton.
  ///
  /// In en, this message translates to:
  /// **'Stop Permanently'**
  String get contractStopButton;

  /// No description provided for @contractStoppedSnack.
  ///
  /// In en, this message translates to:
  /// **'Sync stopped'**
  String get contractStoppedSnack;

  /// No description provided for @contractDeleteTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete this sync?'**
  String get contractDeleteTitle;

  /// No description provided for @contractDeleteBody.
  ///
  /// In en, this message translates to:
  /// **'Remove \"{name}\" from this device? Saved files are never deleted.'**
  String contractDeleteBody(String name);

  /// No description provided for @contractDeletedSnack.
  ///
  /// In en, this message translates to:
  /// **'Deleted \"{name}\"'**
  String contractDeletedSnack(String name);

  /// No description provided for @contractMissingFoundSnack.
  ///
  /// In en, this message translates to:
  /// **'{count} saved files weren\'t found in previous folders'**
  String contractMissingFoundSnack(int count);

  /// No description provided for @contractUpdatedDefaultSnack.
  ///
  /// In en, this message translates to:
  /// **'Using default folder for new files'**
  String get contractUpdatedDefaultSnack;

  /// No description provided for @contractUpdatedDestSnack.
  ///
  /// In en, this message translates to:
  /// **'Updated destination folder for new files'**
  String get contractUpdatedDestSnack;

  /// No description provided for @contractUpdatedRulesSnack.
  ///
  /// In en, this message translates to:
  /// **'Updated destination & layout for new files'**
  String get contractUpdatedRulesSnack;

  /// No description provided for @contractRefreshTitle.
  ///
  /// In en, this message translates to:
  /// **'Request Refresh from {peer}?'**
  String contractRefreshTitle(String peer);

  /// No description provided for @contractRefreshBody.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 saved file is missing locally.} other{{count} saved files are missing locally.}} Ask {peer} to re-send them here? If offline, it starts automatically when reconnected.'**
  String contractRefreshBody(int count, String peer);

  /// No description provided for @contractRefreshButton.
  ///
  /// In en, this message translates to:
  /// **'Request Refresh'**
  String get contractRefreshButton;

  /// No description provided for @contractRefreshSent.
  ///
  /// In en, this message translates to:
  /// **'Refresh request sent to {peer}'**
  String contractRefreshSent(String peer);

  /// No description provided for @contractRefreshQueuedSnack.
  ///
  /// In en, this message translates to:
  /// **'Queued — {peer} will send missing files when it reconnects'**
  String contractRefreshQueuedSnack(String peer);

  /// No description provided for @contractRefreshNoneAvail.
  ///
  /// In en, this message translates to:
  /// **'Missing files are no longer available unchanged on {peer}'**
  String contractRefreshNoneAvail(String peer);

  /// No description provided for @contractRefreshStarting.
  ///
  /// In en, this message translates to:
  /// **'Refreshing {available} of {total} missing files from {peer}…'**
  String contractRefreshStarting(int available, int total, String peer);

  /// No description provided for @contractTitle.
  ///
  /// In en, this message translates to:
  /// **'Sync Details'**
  String get contractTitle;

  /// No description provided for @contractNotFound.
  ///
  /// In en, this message translates to:
  /// **'Sync not found'**
  String get contractNotFound;

  /// No description provided for @contractNotFoundSub.
  ///
  /// In en, this message translates to:
  /// **'This sync no longer exists.'**
  String get contractNotFoundSub;

  /// No description provided for @contractDefaultSuffix.
  ///
  /// In en, this message translates to:
  /// **'{path} (default)'**
  String contractDefaultSuffix(String path);

  /// No description provided for @contractSaveChanges.
  ///
  /// In en, this message translates to:
  /// **'Save Changes'**
  String get contractSaveChanges;

  /// No description provided for @contractMoveCancelled.
  ///
  /// In en, this message translates to:
  /// **'Move cancelled'**
  String get contractMoveCancelled;

  /// No description provided for @contractSourceFolder.
  ///
  /// In en, this message translates to:
  /// **'Source folder'**
  String get contractSourceFolder;

  /// No description provided for @contractReceiverLayout.
  ///
  /// In en, this message translates to:
  /// **'Saved folder layout'**
  String get contractReceiverLayout;

  /// No description provided for @contractOrganizedPrivately.
  ///
  /// In en, this message translates to:
  /// **'Organized privately by {peer}'**
  String contractOrganizedPrivately(String peer);

  /// No description provided for @contractSendingTo.
  ///
  /// In en, this message translates to:
  /// **'Sending to {peer}'**
  String contractSendingTo(String peer);

  /// No description provided for @contractReceivingFrom.
  ///
  /// In en, this message translates to:
  /// **'Receiving from {peer}'**
  String contractReceivingFrom(String peer);

  /// No description provided for @contractOriginalName.
  ///
  /// In en, this message translates to:
  /// **'Original name: {name}'**
  String contractOriginalName(String name);

  /// No description provided for @contractProgressSummary.
  ///
  /// In en, this message translates to:
  /// **'{synced} synced • {pending} pending'**
  String contractProgressSummary(String synced, int pending);

  /// No description provided for @contractUpToDate.
  ///
  /// In en, this message translates to:
  /// **'Already up to date'**
  String get contractUpToDate;

  /// No description provided for @contractInviteSent.
  ///
  /// In en, this message translates to:
  /// **'Sent sync invite to {peer}'**
  String contractInviteSent(String peer);

  /// No description provided for @contractResendInvite.
  ///
  /// In en, this message translates to:
  /// **'Resend Invite'**
  String get contractResendInvite;

  /// No description provided for @contractStopSub.
  ///
  /// In en, this message translates to:
  /// **'Stop this sync permanently on both devices. Saved copies stay safe.'**
  String get contractStopSub;

  /// No description provided for @contractDeleteTileTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete Sync'**
  String get contractDeleteTileTitle;

  /// No description provided for @contractDeleteTileSub.
  ///
  /// In en, this message translates to:
  /// **'Remove from your list. Saved files stay untouched.'**
  String get contractDeleteTileSub;

  /// No description provided for @contractTechDetails.
  ///
  /// In en, this message translates to:
  /// **'Technical details'**
  String get contractTechDetails;

  /// No description provided for @contractSyncId.
  ///
  /// In en, this message translates to:
  /// **'Sync ID'**
  String get contractSyncId;

  /// No description provided for @contractProtocol.
  ///
  /// In en, this message translates to:
  /// **'Protocol'**
  String get contractProtocol;

  /// No description provided for @presetsTitle.
  ///
  /// In en, this message translates to:
  /// **'Organization Presets'**
  String get presetsTitle;

  /// No description provided for @presetsCreatedSnack.
  ///
  /// In en, this message translates to:
  /// **'Preset created'**
  String get presetsCreatedSnack;

  /// No description provided for @presetsUpdatedSnack.
  ///
  /// In en, this message translates to:
  /// **'Preset updated'**
  String get presetsUpdatedSnack;

  /// No description provided for @presetsDeleteTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete \"{name}\"?'**
  String presetsDeleteTitle(String name);

  /// No description provided for @presetsDeleteBody.
  ///
  /// In en, this message translates to:
  /// **'Removes this preset. Existing syncs and saved files are not affected.'**
  String get presetsDeleteBody;

  /// No description provided for @presetsDeletedSnack.
  ///
  /// In en, this message translates to:
  /// **'Deleted \"{name}\"'**
  String presetsDeletedSnack(String name);

  /// No description provided for @presetsRestoreTitle.
  ///
  /// In en, this message translates to:
  /// **'Restore default presets?'**
  String get presetsRestoreTitle;

  /// No description provided for @presetsRestoreBody.
  ///
  /// In en, this message translates to:
  /// **'Resets to the 4 built-in presets. Existing syncs are not affected.'**
  String get presetsRestoreBody;

  /// No description provided for @presetsRestoredSnack.
  ///
  /// In en, this message translates to:
  /// **'Default presets restored'**
  String get presetsRestoredSnack;

  /// No description provided for @presetsNewButton.
  ///
  /// In en, this message translates to:
  /// **'New Preset'**
  String get presetsNewButton;

  /// No description provided for @presetsEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No presets yet'**
  String get presetsEmptyTitle;

  /// No description provided for @presetsEmptySub.
  ///
  /// In en, this message translates to:
  /// **'Create a preset or restore the defaults to organize incoming files.'**
  String get presetsEmptySub;

  /// No description provided for @presetsIntro.
  ///
  /// In en, this message translates to:
  /// **'Presets organize incoming files in one tap and stay private on this device.'**
  String get presetsIntro;

  /// No description provided for @presetsEditTooltip.
  ///
  /// In en, this message translates to:
  /// **'Edit preset'**
  String get presetsEditTooltip;

  /// No description provided for @presetsDeleteTooltip.
  ///
  /// In en, this message translates to:
  /// **'Delete preset'**
  String get presetsDeleteTooltip;

  /// No description provided for @presetEditorPhoto.
  ///
  /// In en, this message translates to:
  /// **'Photo'**
  String get presetEditorPhoto;

  /// No description provided for @presetEditorVideo.
  ///
  /// In en, this message translates to:
  /// **'Video'**
  String get presetEditorVideo;

  /// No description provided for @presetEditorDocument.
  ///
  /// In en, this message translates to:
  /// **'Document'**
  String get presetEditorDocument;

  /// No description provided for @presetEditorNoDate.
  ///
  /// In en, this message translates to:
  /// **'No date'**
  String get presetEditorNoDate;

  /// No description provided for @presetEditorEmptyTemplate.
  ///
  /// In en, this message translates to:
  /// **'Template cannot be empty'**
  String get presetEditorEmptyTemplate;

  /// No description provided for @presetEditorFolderPathOpt.
  ///
  /// In en, this message translates to:
  /// **'Folder path (optional)'**
  String get presetEditorFolderPathOpt;

  /// No description provided for @presetEditorUsePath.
  ///
  /// In en, this message translates to:
  /// **'Use Folder'**
  String get presetEditorUsePath;

  /// No description provided for @presetEditorDiscardTitle.
  ///
  /// In en, this message translates to:
  /// **'Discard unsaved changes?'**
  String get presetEditorDiscardTitle;

  /// No description provided for @presetEditorDiscardBody.
  ///
  /// In en, this message translates to:
  /// **'Your changes haven\'t been saved yet.'**
  String get presetEditorDiscardBody;

  /// No description provided for @presetEditorKeepEditing.
  ///
  /// In en, this message translates to:
  /// **'Keep Editing'**
  String get presetEditorKeepEditing;

  /// No description provided for @presetEditorApplyReturn.
  ///
  /// In en, this message translates to:
  /// **'Apply & Return'**
  String get presetEditorApplyReturn;

  /// No description provided for @presetEditorEnterName.
  ///
  /// In en, this message translates to:
  /// **'Enter a name for your preset'**
  String get presetEditorEnterName;

  /// No description provided for @presetEditorTitleNew.
  ///
  /// In en, this message translates to:
  /// **'New Preset'**
  String get presetEditorTitleNew;

  /// No description provided for @presetEditorTitleEdit.
  ///
  /// In en, this message translates to:
  /// **'Edit Preset'**
  String get presetEditorTitleEdit;

  /// No description provided for @presetEditorTitleApprove.
  ///
  /// In en, this message translates to:
  /// **'Customize Organization'**
  String get presetEditorTitleApprove;

  /// No description provided for @presetEditorTitleContract.
  ///
  /// In en, this message translates to:
  /// **'Edit Destination & Rules'**
  String get presetEditorTitleContract;

  /// No description provided for @presetEditorSavePreset.
  ///
  /// In en, this message translates to:
  /// **'Save Preset'**
  String get presetEditorSavePreset;

  /// No description provided for @presetEditorApplyRules.
  ///
  /// In en, this message translates to:
  /// **'Apply Rules'**
  String get presetEditorApplyRules;

  /// No description provided for @presetEditorSaveAsTitle.
  ///
  /// In en, this message translates to:
  /// **'Save as reusable preset'**
  String get presetEditorSaveAsTitle;

  /// No description provided for @presetEditorSaveAsSub.
  ///
  /// In en, this message translates to:
  /// **'Reuse this layout for future syncs'**
  String get presetEditorSaveAsSub;

  /// No description provided for @presetEditorSectionDetails.
  ///
  /// In en, this message translates to:
  /// **'Preset details'**
  String get presetEditorSectionDetails;

  /// No description provided for @presetEditorNameLabel.
  ///
  /// In en, this message translates to:
  /// **'Preset name'**
  String get presetEditorNameLabel;

  /// No description provided for @presetEditorNameHint.
  ///
  /// In en, this message translates to:
  /// **'e.g. Home Photo Library'**
  String get presetEditorNameHint;

  /// No description provided for @presetEditorSubLabel.
  ///
  /// In en, this message translates to:
  /// **'Short subtitle (optional)'**
  String get presetEditorSubLabel;

  /// No description provided for @presetEditorSubHint.
  ///
  /// In en, this message translates to:
  /// **'e.g. Photos by month & device'**
  String get presetEditorSubHint;

  /// No description provided for @presetEditorIconLabel.
  ///
  /// In en, this message translates to:
  /// **'Icon'**
  String get presetEditorIconLabel;

  /// No description provided for @presetEditorDefaultFolder.
  ///
  /// In en, this message translates to:
  /// **'Default destination folder (optional)'**
  String get presetEditorDefaultFolder;

  /// No description provided for @presetEditorDestFolder.
  ///
  /// In en, this message translates to:
  /// **'Destination folder'**
  String get presetEditorDestFolder;

  /// No description provided for @presetEditorSafLabel.
  ///
  /// In en, this message translates to:
  /// **'Folder (tap Browse to select)'**
  String get presetEditorSafLabel;

  /// No description provided for @presetEditorDesktopLabel.
  ///
  /// In en, this message translates to:
  /// **'Folder path (blank for automatic subfolder)'**
  String get presetEditorDesktopLabel;

  /// No description provided for @presetEditorSafHint.
  ///
  /// In en, this message translates to:
  /// **'Tap Browse to pick a folder'**
  String get presetEditorSafHint;

  /// No description provided for @presetEditorClearFolder.
  ///
  /// In en, this message translates to:
  /// **'Clear folder'**
  String get presetEditorClearFolder;

  /// No description provided for @presetEditorSectionPattern.
  ///
  /// In en, this message translates to:
  /// **'Folder & filename layout'**
  String get presetEditorSectionPattern;

  /// No description provided for @presetEditorPatternHint.
  ///
  /// In en, this message translates to:
  /// **'Use placeholders in folders or filenames, e.g. {example}.'**
  String presetEditorPatternHint(String example);

  /// No description provided for @presetEditorTemplateLabel.
  ///
  /// In en, this message translates to:
  /// **'Template'**
  String get presetEditorTemplateLabel;

  /// No description provided for @presetEditorLivePreview.
  ///
  /// In en, this message translates to:
  /// **'Live preview'**
  String get presetEditorLivePreview;

  /// No description provided for @presetEditorTimezoneLabel.
  ///
  /// In en, this message translates to:
  /// **'Timezone'**
  String get presetEditorTimezoneLabel;

  /// No description provided for @presetEditorTimezoneHint.
  ///
  /// In en, this message translates to:
  /// **'UTC or Europe/Berlin'**
  String get presetEditorTimezoneHint;

  /// No description provided for @presetEditorFallbackLabel.
  ///
  /// In en, this message translates to:
  /// **'Fallback when date is missing'**
  String get presetEditorFallbackLabel;

  /// No description provided for @presetEditorManageTypes.
  ///
  /// In en, this message translates to:
  /// **'File Types'**
  String get presetEditorManageTypes;

  /// No description provided for @presetEditorManageTypesSub.
  ///
  /// In en, this message translates to:
  /// **'Choose which file extensions match each type'**
  String get presetEditorManageTypesSub;

  /// No description provided for @fileTypesTitle.
  ///
  /// In en, this message translates to:
  /// **'File Types'**
  String get fileTypesTitle;

  /// No description provided for @fileTypesEnterName.
  ///
  /// In en, this message translates to:
  /// **'Enter a name (e.g. Photos, RAW, Docs)'**
  String get fileTypesEnterName;

  /// No description provided for @fileTypesSavedSnack.
  ///
  /// In en, this message translates to:
  /// **'Saved \"{name}\"'**
  String fileTypesSavedSnack(String name);

  /// No description provided for @fileTypesReassignTitle.
  ///
  /// In en, this message translates to:
  /// **'Move extension?'**
  String get fileTypesReassignTitle;

  /// No description provided for @fileTypesReassignBody.
  ///
  /// In en, this message translates to:
  /// **'{message}.\n\nMove it to \"{name}\"?'**
  String fileTypesReassignBody(String message, String name);

  /// No description provided for @fileTypesReassignButton.
  ///
  /// In en, this message translates to:
  /// **'Move'**
  String get fileTypesReassignButton;

  /// No description provided for @fileTypesRenameFallback.
  ///
  /// In en, this message translates to:
  /// **'Rename \"{name}\"'**
  String fileTypesRenameFallback(String name);

  /// No description provided for @fileTypesEditTitle.
  ///
  /// In en, this message translates to:
  /// **'Edit \"{name}\"'**
  String fileTypesEditTitle(String name);

  /// No description provided for @fileTypesAddTitle.
  ///
  /// In en, this message translates to:
  /// **'Add File Type'**
  String get fileTypesAddTitle;

  /// No description provided for @fileTypesCategoryLabel.
  ///
  /// In en, this message translates to:
  /// **'Category name'**
  String get fileTypesCategoryLabel;

  /// No description provided for @fileTypesCategoryHint.
  ///
  /// In en, this message translates to:
  /// **'e.g. Pictures, Movies, RAW, Docs'**
  String get fileTypesCategoryHint;

  /// No description provided for @fileTypesExtLabel.
  ///
  /// In en, this message translates to:
  /// **'File extensions'**
  String get fileTypesExtLabel;

  /// No description provided for @fileTypesExtHint.
  ///
  /// In en, this message translates to:
  /// **'e.g. cr3, dng, nef, arw'**
  String get fileTypesExtHint;

  /// No description provided for @fileTypesMediaLabel.
  ///
  /// In en, this message translates to:
  /// **'Media types (optional)'**
  String get fileTypesMediaLabel;

  /// No description provided for @fileTypesMediaHint.
  ///
  /// In en, this message translates to:
  /// **'e.g. image/x-canon-cr3, image/*'**
  String get fileTypesMediaHint;

  /// No description provided for @fileTypesFallbackHelper.
  ///
  /// In en, this message translates to:
  /// **'Catches files that don\'t match another type. You can rename its folder (e.g. OTHER → Misc).'**
  String get fileTypesFallbackHelper;

  /// No description provided for @fileTypesDeleteTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete \"{name}\"?'**
  String fileTypesDeleteTitle(String name);

  /// No description provided for @fileTypesDeleteBody.
  ///
  /// In en, this message translates to:
  /// **'Future files of this type will go to OTHER. Already saved files are not moved.'**
  String get fileTypesDeleteBody;

  /// No description provided for @fileTypesDeletedSnack.
  ///
  /// In en, this message translates to:
  /// **'Deleted \"{name}\"'**
  String fileTypesDeletedSnack(String name);

  /// No description provided for @fileTypesRestoreTitle.
  ///
  /// In en, this message translates to:
  /// **'Restore default file types?'**
  String get fileTypesRestoreTitle;

  /// No description provided for @fileTypesRestoreBody.
  ///
  /// In en, this message translates to:
  /// **'Resets default types and removes custom ones. Saved files are not affected.'**
  String get fileTypesRestoreBody;

  /// No description provided for @fileTypesRestoredSnack.
  ///
  /// In en, this message translates to:
  /// **'Default file types restored'**
  String get fileTypesRestoredSnack;

  /// No description provided for @fileTypesAddButton.
  ///
  /// In en, this message translates to:
  /// **'Add Type'**
  String get fileTypesAddButton;

  /// No description provided for @fileTypesIntro.
  ///
  /// In en, this message translates to:
  /// **'Group file extensions into folder categories. Applies to newly received files only.'**
  String get fileTypesIntro;

  /// No description provided for @fileTypesFallbackBadge.
  ///
  /// In en, this message translates to:
  /// **'All other files'**
  String get fileTypesFallbackBadge;

  /// No description provided for @fileTypesEditTooltip.
  ///
  /// In en, this message translates to:
  /// **'Edit {name}'**
  String fileTypesEditTooltip(String name);

  /// No description provided for @fileTypesRenameTooltip.
  ///
  /// In en, this message translates to:
  /// **'Rename {name}'**
  String fileTypesRenameTooltip(String name);

  /// No description provided for @fileTypesDeleteTooltip.
  ///
  /// In en, this message translates to:
  /// **'Delete {name}'**
  String fileTypesDeleteTooltip(String name);

  /// No description provided for @logsTitle.
  ///
  /// In en, this message translates to:
  /// **'Diagnostic Logs'**
  String get logsTitle;

  /// No description provided for @logsSavedSnack.
  ///
  /// In en, this message translates to:
  /// **'Logs saved to {path}'**
  String logsSavedSnack(String path);

  /// No description provided for @logsExportCancelled.
  ///
  /// In en, this message translates to:
  /// **'Export cancelled'**
  String get logsExportCancelled;

  /// No description provided for @logsExportError.
  ///
  /// In en, this message translates to:
  /// **'Could not export logs: {error}'**
  String logsExportError(String error);

  /// No description provided for @logsCopiedSnack.
  ///
  /// In en, this message translates to:
  /// **'Logs copied'**
  String get logsCopiedSnack;

  /// No description provided for @logsDownloadButton.
  ///
  /// In en, this message translates to:
  /// **'Download Logs'**
  String get logsDownloadButton;

  /// No description provided for @logsCopyTooltip.
  ///
  /// In en, this message translates to:
  /// **'Copy logs'**
  String get logsCopyTooltip;

  /// No description provided for @logsClearTooltip.
  ///
  /// In en, this message translates to:
  /// **'Clear view'**
  String get logsClearTooltip;

  /// No description provided for @logsFilterAll.
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get logsFilterAll;

  /// No description provided for @logsFilterInfo.
  ///
  /// In en, this message translates to:
  /// **'Info'**
  String get logsFilterInfo;

  /// No description provided for @logsFilterWarnError.
  ///
  /// In en, this message translates to:
  /// **'Warn / Error'**
  String get logsFilterWarnError;

  /// No description provided for @logsFollow.
  ///
  /// In en, this message translates to:
  /// **'Follow'**
  String get logsFollow;

  /// No description provided for @logsSearchHint.
  ///
  /// In en, this message translates to:
  /// **'Search logs (e.g. sync, device, error)…'**
  String get logsSearchHint;

  /// No description provided for @logsEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No matching logs'**
  String get logsEmptyTitle;

  /// No description provided for @logsEmptySub.
  ///
  /// In en, this message translates to:
  /// **'Activity, transfers, and errors will appear here.'**
  String get logsEmptySub;

  /// No description provided for @settingsTitle.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get settingsTitle;

  /// No description provided for @settingsSectionDevice.
  ///
  /// In en, this message translates to:
  /// **'This Device'**
  String get settingsSectionDevice;

  /// No description provided for @settingsDeviceName.
  ///
  /// In en, this message translates to:
  /// **'Device Name'**
  String get settingsDeviceName;

  /// No description provided for @settingsDeviceNameLabel.
  ///
  /// In en, this message translates to:
  /// **'Display name shown to other devices'**
  String get settingsDeviceNameLabel;

  /// No description provided for @settingsDeviceNameUpdated.
  ///
  /// In en, this message translates to:
  /// **'Device name updated'**
  String get settingsDeviceNameUpdated;

  /// No description provided for @settingsNetworkAddress.
  ///
  /// In en, this message translates to:
  /// **'Network Address'**
  String get settingsNetworkAddress;

  /// No description provided for @settingsAddressCopied.
  ///
  /// In en, this message translates to:
  /// **'Address copied'**
  String get settingsAddressCopied;

  /// No description provided for @settingsDeviceId.
  ///
  /// In en, this message translates to:
  /// **'Device ID'**
  String get settingsDeviceId;

  /// No description provided for @settingsDeviceIdCopied.
  ///
  /// In en, this message translates to:
  /// **'Device ID copied'**
  String get settingsDeviceIdCopied;

  /// No description provided for @settingsListeningPort.
  ///
  /// In en, this message translates to:
  /// **'Listening Port'**
  String get settingsListeningPort;

  /// No description provided for @settingsPortDialogBody.
  ///
  /// In en, this message translates to:
  /// **'Leave empty for automatic, or set a fixed port (e.g. 49210).'**
  String get settingsPortDialogBody;

  /// No description provided for @settingsPortFieldLabel.
  ///
  /// In en, this message translates to:
  /// **'Port (optional)'**
  String get settingsPortFieldLabel;

  /// No description provided for @settingsPortHint.
  ///
  /// In en, this message translates to:
  /// **'Automatic'**
  String get settingsPortHint;

  /// No description provided for @settingsPortInvalid.
  ///
  /// In en, this message translates to:
  /// **'Enter a port between 1024 and 65535'**
  String get settingsPortInvalid;

  /// No description provided for @settingsPortAutoSnack.
  ///
  /// In en, this message translates to:
  /// **'Switched to automatic port'**
  String get settingsPortAutoSnack;

  /// No description provided for @settingsPortFixedSnack.
  ///
  /// In en, this message translates to:
  /// **'Listening on port {port}'**
  String settingsPortFixedSnack(int port);

  /// No description provided for @settingsPortFixed.
  ///
  /// In en, this message translates to:
  /// **'Fixed ({port})'**
  String settingsPortFixed(int port);

  /// No description provided for @settingsPortDefault.
  ///
  /// In en, this message translates to:
  /// **'Default (49210)'**
  String get settingsPortDefault;

  /// No description provided for @settingsWifiDiscovery.
  ///
  /// In en, this message translates to:
  /// **'Wi-Fi Discovery'**
  String get settingsWifiDiscovery;

  /// No description provided for @settingsWifiDiscoverySub.
  ///
  /// In en, this message translates to:
  /// **'Finds nearby devices automatically on Wi-Fi'**
  String get settingsWifiDiscoverySub;

  /// No description provided for @settingsSectionSync.
  ///
  /// In en, this message translates to:
  /// **'Sync Behavior'**
  String get settingsSectionSync;

  /// No description provided for @settingsAutoSync.
  ///
  /// In en, this message translates to:
  /// **'Auto-Sync on Wi-Fi'**
  String get settingsAutoSync;

  /// No description provided for @settingsAutoSyncSub.
  ///
  /// In en, this message translates to:
  /// **'Sync automatically when devices are on the same network'**
  String get settingsAutoSyncSub;

  /// No description provided for @settingsBackgroundPerm.
  ///
  /// In en, this message translates to:
  /// **'Background Sync Permission'**
  String get settingsBackgroundPerm;

  /// No description provided for @settingsBackgroundAllowed.
  ///
  /// In en, this message translates to:
  /// **'Allowed — syncs in the background'**
  String get settingsBackgroundAllowed;

  /// No description provided for @settingsBackgroundRestricted.
  ///
  /// In en, this message translates to:
  /// **'Restricted by battery saver — tap to allow'**
  String get settingsBackgroundRestricted;

  /// No description provided for @settingsResetDirectTitle.
  ///
  /// In en, this message translates to:
  /// **'Reset Direct Link Credentials'**
  String get settingsResetDirectTitle;

  /// No description provided for @settingsResetDirectDialogTitle.
  ///
  /// In en, this message translates to:
  /// **'Reset Direct Link Credentials?'**
  String get settingsResetDirectDialogTitle;

  /// No description provided for @settingsResetDirectBody.
  ///
  /// In en, this message translates to:
  /// **'Creates a new Direct Link QR for this phone. Other phones will need to scan it once to reconnect.'**
  String get settingsResetDirectBody;

  /// No description provided for @settingsResetDirectSub.
  ///
  /// In en, this message translates to:
  /// **'Generate a new Direct Link QR for this phone'**
  String get settingsResetDirectSub;

  /// No description provided for @settingsResetDirectButton.
  ///
  /// In en, this message translates to:
  /// **'Reset Credentials'**
  String get settingsResetDirectButton;

  /// No description provided for @settingsResetDirectSnack.
  ///
  /// In en, this message translates to:
  /// **'Direct Link credentials reset. Share your new QR next time you host.'**
  String get settingsResetDirectSnack;

  /// No description provided for @settingsSectionStorage.
  ///
  /// In en, this message translates to:
  /// **'Storage & Organization'**
  String get settingsSectionStorage;

  /// No description provided for @settingsDefaultFolder.
  ///
  /// In en, this message translates to:
  /// **'Default Received Folder'**
  String get settingsDefaultFolder;

  /// No description provided for @settingsDefaultFolderUpdated.
  ///
  /// In en, this message translates to:
  /// **'Default received folder updated for new syncs.'**
  String get settingsDefaultFolderUpdated;

  /// No description provided for @settingsDefaultFolderNotAvailable.
  ///
  /// In en, this message translates to:
  /// **'Not available'**
  String get settingsDefaultFolderNotAvailable;

  /// No description provided for @settingsDefaultFolderNotSet.
  ///
  /// In en, this message translates to:
  /// **'Not set — choose a folder on this device for new incoming syncs.'**
  String get settingsDefaultFolderNotSet;

  /// No description provided for @settingsDefaultFolderConfigured.
  ///
  /// In en, this message translates to:
  /// **'{path}{freePart}\nUsed for new incoming syncs.'**
  String settingsDefaultFolderConfigured(String path, String freePart);

  /// No description provided for @settingsFreeSpace.
  ///
  /// In en, this message translates to:
  /// **' • {size} free'**
  String settingsFreeSpace(String size);

  /// No description provided for @settingsAppPrivateOpenError.
  ///
  /// In en, this message translates to:
  /// **'This folder is in app-private storage. Choose a shared folder instead.'**
  String get settingsAppPrivateOpenError;

  /// No description provided for @settingsPresetsSubEmpty.
  ///
  /// In en, this message translates to:
  /// **'Manage folder presets'**
  String get settingsPresetsSubEmpty;

  /// No description provided for @settingsPresetsSubCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 saved preset} other{{count} saved presets}}'**
  String settingsPresetsSubCount(int count);

  /// No description provided for @settingsFileTypesSubEmpty.
  ///
  /// In en, this message translates to:
  /// **'Customize file type folders'**
  String get settingsFileTypesSubEmpty;

  /// No description provided for @settingsSectionBackup.
  ///
  /// In en, this message translates to:
  /// **'Backup & Restore'**
  String get settingsSectionBackup;

  /// No description provided for @settingsExportBackup.
  ///
  /// In en, this message translates to:
  /// **'Export Backup'**
  String get settingsExportBackup;

  /// No description provided for @settingsExportBackupSub.
  ///
  /// In en, this message translates to:
  /// **'Save paired devices and syncs to a file'**
  String get settingsExportBackupSub;

  /// No description provided for @settingsExportDialogBody.
  ///
  /// In en, this message translates to:
  /// **'Saves this device\'s identity, paired devices, and syncs to a backup file.'**
  String get settingsExportDialogBody;

  /// No description provided for @settingsExportIncludeHistory.
  ///
  /// In en, this message translates to:
  /// **'Include sync history'**
  String get settingsExportIncludeHistory;

  /// No description provided for @settingsExportIncludeHistorySub.
  ///
  /// In en, this message translates to:
  /// **'Include past file records and activity feed (larger file)'**
  String get settingsExportIncludeHistorySub;

  /// No description provided for @settingsExportPassphraseLabel.
  ///
  /// In en, this message translates to:
  /// **'Passphrase (required)'**
  String get settingsExportPassphraseLabel;

  /// No description provided for @settingsExportPassphraseHint.
  ///
  /// In en, this message translates to:
  /// **'At least 8 characters to encrypt your device key'**
  String get settingsExportPassphraseHint;

  /// No description provided for @settingsExportButton.
  ///
  /// In en, this message translates to:
  /// **'Export'**
  String get settingsExportButton;

  /// No description provided for @settingsExportedPathSnack.
  ///
  /// In en, this message translates to:
  /// **'Backup exported to {path} ({devices}, {syncs})'**
  String settingsExportedPathSnack(String path, String devices, String syncs);

  /// No description provided for @settingsExportedSnack.
  ///
  /// In en, this message translates to:
  /// **'Backup exported ({devices}, {syncs})'**
  String settingsExportedSnack(String devices, String syncs);

  /// No description provided for @settingsImportBackup.
  ///
  /// In en, this message translates to:
  /// **'Import Backup'**
  String get settingsImportBackup;

  /// No description provided for @settingsImportBackupSub.
  ///
  /// In en, this message translates to:
  /// **'Restore paired devices and syncs from a file'**
  String get settingsImportBackupSub;

  /// No description provided for @settingsImportInvalid.
  ///
  /// In en, this message translates to:
  /// **'Selected file is not a valid ORCSync backup.'**
  String get settingsImportInvalid;

  /// No description provided for @settingsImportReadError.
  ///
  /// In en, this message translates to:
  /// **'Could not read backup file: {error}'**
  String settingsImportReadError(String error);

  /// No description provided for @settingsImportDialogTitle.
  ///
  /// In en, this message translates to:
  /// **'Restore from Backup?'**
  String get settingsImportDialogTitle;

  /// No description provided for @settingsImportFromDevice.
  ///
  /// In en, this message translates to:
  /// **'Backup from \"{device}\"'**
  String settingsImportFromDevice(String device);

  /// No description provided for @settingsImportCounts.
  ///
  /// In en, this message translates to:
  /// **'{peers} paired {peers, plural, =1{device} other{devices}}, {syncs} {syncs, plural, =1{sync} other{syncs}}'**
  String settingsImportCounts(int peers, int syncs);

  /// No description provided for @settingsImportWithHistory.
  ///
  /// In en, this message translates to:
  /// **' (includes history)'**
  String get settingsImportWithHistory;

  /// No description provided for @settingsImportWithoutHistory.
  ///
  /// In en, this message translates to:
  /// **' (without history)'**
  String get settingsImportWithoutHistory;

  /// No description provided for @settingsImportDialogBody.
  ///
  /// In en, this message translates to:
  /// **'Replaces this device\'s paired devices and syncs with the backup. Saved files are never deleted.'**
  String get settingsImportDialogBody;

  /// No description provided for @settingsImportPassphraseLabel.
  ///
  /// In en, this message translates to:
  /// **'Backup passphrase'**
  String get settingsImportPassphraseLabel;

  /// No description provided for @settingsImportButton.
  ///
  /// In en, this message translates to:
  /// **'Restore Backup'**
  String get settingsImportButton;

  /// No description provided for @settingsRestoredSnack.
  ///
  /// In en, this message translates to:
  /// **'Restored {devices} and {syncs}'**
  String settingsRestoredSnack(String devices, String syncs);

  /// No description provided for @settingsSyncCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 sync} other{{count} syncs}}'**
  String settingsSyncCount(int count);

  /// No description provided for @settingsSectionAppearance.
  ///
  /// In en, this message translates to:
  /// **'Appearance'**
  String get settingsSectionAppearance;

  /// No description provided for @settingsTheme.
  ///
  /// In en, this message translates to:
  /// **'Theme'**
  String get settingsTheme;

  /// No description provided for @settingsThemeDark.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get settingsThemeDark;

  /// No description provided for @settingsThemeLight.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get settingsThemeLight;

  /// No description provided for @settingsThemeSystem.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get settingsThemeSystem;

  /// No description provided for @settingsLanguage.
  ///
  /// In en, this message translates to:
  /// **'Language'**
  String get settingsLanguage;

  /// No description provided for @settingsLanguageAuto.
  ///
  /// In en, this message translates to:
  /// **'Auto'**
  String get settingsLanguageAuto;

  /// No description provided for @settingsLanguageFollowSystem.
  ///
  /// In en, this message translates to:
  /// **'Follow device language'**
  String get settingsLanguageFollowSystem;

  /// No description provided for @settingsSectionDiagnostics.
  ///
  /// In en, this message translates to:
  /// **'Diagnostics'**
  String get settingsSectionDiagnostics;

  /// No description provided for @settingsDiagnosticLogsSub.
  ///
  /// In en, this message translates to:
  /// **'View, copy, or export app logs'**
  String get settingsDiagnosticLogsSub;

  /// No description provided for @settingsQuitApp.
  ///
  /// In en, this message translates to:
  /// **'Quit ORCSync Completely'**
  String get settingsQuitApp;

  /// No description provided for @settingsQuitAppSub.
  ///
  /// In en, this message translates to:
  /// **'Stop background sync and close the app'**
  String get settingsQuitAppSub;

  /// No description provided for @settingsSectionAbout.
  ///
  /// In en, this message translates to:
  /// **'About ORCSync'**
  String get settingsSectionAbout;

  /// No description provided for @settingsAboutVersion.
  ///
  /// In en, this message translates to:
  /// **'ORCSync {appVersion} • Core {coreVersion}'**
  String settingsAboutVersion(String appVersion, String coreVersion);

  /// No description provided for @settingsAboutNote.
  ///
  /// In en, this message translates to:
  /// **'Deleting a file on the sender never deletes copies already saved on the receiver.'**
  String get settingsAboutNote;

  /// No description provided for @settingsAboutPrivacyPolicy.
  ///
  /// In en, this message translates to:
  /// **'Privacy Policy'**
  String get settingsAboutPrivacyPolicy;

  /// No description provided for @settingsAboutPrivacyPolicySub.
  ///
  /// In en, this message translates to:
  /// **'orcsoftware.org/orcsync/privacy'**
  String get settingsAboutPrivacyPolicySub;

  /// No description provided for @settingsAboutWebsite.
  ///
  /// In en, this message translates to:
  /// **'Website & Support'**
  String get settingsAboutWebsite;

  /// No description provided for @settingsAboutWebsiteSub.
  ///
  /// In en, this message translates to:
  /// **'orcsoftware.org/orcsync'**
  String get settingsAboutWebsiteSub;

  /// No description provided for @settingsAboutLicenses.
  ///
  /// In en, this message translates to:
  /// **'Open-Source Licenses'**
  String get settingsAboutLicenses;

  /// No description provided for @settingsAboutLicensesSub.
  ///
  /// In en, this message translates to:
  /// **'Third-party software notices'**
  String get settingsAboutLicensesSub;

  /// No description provided for @settingsAboutLinkCopied.
  ///
  /// In en, this message translates to:
  /// **'Link copied: {url}'**
  String settingsAboutLinkCopied(String url);

  /// No description provided for @suggestionPhotosVideos.
  ///
  /// In en, this message translates to:
  /// **'Photos & Videos'**
  String get suggestionPhotosVideos;

  /// No description provided for @suggestionDocuments.
  ///
  /// In en, this message translates to:
  /// **'Documents'**
  String get suggestionDocuments;

  /// No description provided for @suggestionTypeYearMonth.
  ///
  /// In en, this message translates to:
  /// **'File Type / Year-Month'**
  String get suggestionTypeYearMonth;

  /// No description provided for @suggestionYearMonth.
  ///
  /// In en, this message translates to:
  /// **'Year / Month'**
  String get suggestionYearMonth;

  /// No description provided for @suggestionDateFilename.
  ///
  /// In en, this message translates to:
  /// **'Date in Filename'**
  String get suggestionDateFilename;

  /// No description provided for @suggestionTypeUnsorted.
  ///
  /// In en, this message translates to:
  /// **'File Type / Unsorted'**
  String get suggestionTypeUnsorted;

  /// No description provided for @suggestionUnsortedFolders.
  ///
  /// In en, this message translates to:
  /// **'Unsorted / Original Folders'**
  String get suggestionUnsortedFolders;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en', 'nl', 'ru'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
    case 'nl':
      return AppLocalizationsNl();
    case 'ru':
      return AppLocalizationsRu();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
