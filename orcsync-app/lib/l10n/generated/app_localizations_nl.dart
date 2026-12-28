// ignore_for_file: deprecated_member_use

// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Dutch Flemish (`nl`).
class AppLocalizationsNl extends AppLocalizations {
  AppLocalizationsNl([String locale = 'nl']) : super(locale);

  @override
  String get appTitle => 'ORCSync';

  @override
  String get commonCancel => 'Annuleren';

  @override
  String get commonSave => 'Opslaan';

  @override
  String get commonApply => 'Toepassen';

  @override
  String get commonDelete => 'Verwijderen';

  @override
  String get commonRemove => 'Verwijderen';

  @override
  String get commonDiscard => 'Verwerpen';

  @override
  String get commonRetry => 'Opnieuw';

  @override
  String get commonRefresh => 'Vernieuwen';

  @override
  String get commonDismiss => 'Sluiten';

  @override
  String get commonDetails => 'Details';

  @override
  String get commonReview => 'Bekijken';

  @override
  String get commonDecline => 'Weigeren';

  @override
  String get commonTrust => 'Vertrouwen';

  @override
  String get commonPair => 'Koppelen';

  @override
  String get commonAdd => 'Toevoegen';

  @override
  String get commonChoose => 'Kiezen';

  @override
  String get commonChange => 'Wijzigen';

  @override
  String get commonBrowse => 'Bladeren';

  @override
  String get commonPaste => 'Plakken';

  @override
  String get commonEdit => 'Bewerken';

  @override
  String get commonRename => 'Hernoemen';

  @override
  String get commonReset => 'Herstellen';

  @override
  String get commonEnd => 'Stoppen';

  @override
  String get commonAllow => 'Toestaan';

  @override
  String get commonNotNow => 'Niet nu';

  @override
  String get commonOpenFolder => 'Map openen';

  @override
  String get commonOpenFolderTooltip => 'Map openen';

  @override
  String get commonSyncNow => 'Nu synchroniseren';

  @override
  String get commonSyncing => 'Synchroniseren…';

  @override
  String get commonPause => 'Pauzeren';

  @override
  String get commonResume => 'Hervatten';

  @override
  String get commonScan => 'Zoeken';

  @override
  String get commonScanning => 'Zoeken…';

  @override
  String get commonLoading => 'Laden…';

  @override
  String get commonHide => 'Verbergen';

  @override
  String get commonFull => 'Volledig';

  @override
  String get commonUnlimited => 'Onbeperkt';

  @override
  String get commonCustomEllipsis => 'Aangepast…';

  @override
  String get commonAllFiles => 'Alle bestanden';

  @override
  String get commonOneTime => 'Eenmalig';

  @override
  String get commonReceiving => 'Ontvangen';

  @override
  String get commonSending => 'Verzenden';

  @override
  String get commonReceived => 'Ontvangen';

  @override
  String get commonSent => 'Verzonden';

  @override
  String get commonIncoming => 'Inkomend';

  @override
  String get commonOutgoing => 'Uitgaand';

  @override
  String get commonSystem => 'Systeem';

  @override
  String get commonThisDevice => 'Dit apparaat';

  @override
  String get commonOtherDevice => 'het andere apparaat';

  @override
  String get commonUnnamedDevice => 'Naamloos apparaat';

  @override
  String get commonOrcsyncDevice => 'ORCSync-apparaat';

  @override
  String get commonFolder => 'Map';

  @override
  String get commonLocalFolder => 'Lokale map';

  @override
  String get commonAndroidFolder => 'Android-map';

  @override
  String get commonDefaultFolder => 'Standaardmap';

  @override
  String get commonSavedFolder => 'Doelmap';

  @override
  String get commonSavedSync => 'Opgeslagen sync';

  @override
  String get commonSync => 'Sync';

  @override
  String get commonLogs => 'Logs';

  @override
  String get commonViewLogs => 'Logs bekijken';

  @override
  String get commonSettings => 'Instellingen';

  @override
  String get commonDirectLink => 'Direct Link';

  @override
  String get commonRestoreDefaults => 'Standaard herstellen';

  @override
  String get commonMoreOptions => 'Meer opties';

  @override
  String commonCouldNotOpenFolder(String path) {
    return 'Kan map niet openen ($path)';
  }

  @override
  String commonCouldNotOpenNamedFolder(String name, String path) {
    return 'Kan \"$name\" niet openen ($path)';
  }

  @override
  String commonFileCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bestanden',
      one: '1 bestand',
    );
    return '$_temp0';
  }

  @override
  String commonDeviceCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count apparaten',
      one: '1 apparaat',
    );
    return '$_temp0';
  }

  @override
  String commonSyncRuleCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count synchronisaties',
      one: '1 synchronisatie',
    );
    return '$_temp0';
  }

  @override
  String get statusOnline => 'Online';

  @override
  String get statusOffline => 'Offline';

  @override
  String get statusChecking => 'Controleren…';

  @override
  String get statusRevoked => 'Ingetrokken';

  @override
  String get statusWifi => 'Wi-Fi';

  @override
  String get statusActive => 'Actief';

  @override
  String get statusExpired => 'Verlopen';

  @override
  String get statusPendingApproval => 'Wacht op akkoord';

  @override
  String get statusPaused => 'Gepauzeerd';

  @override
  String get statusDeclined => 'Geweigerd';

  @override
  String get statusStopped => 'Gestopt';

  @override
  String get statusCompleted => 'Voltooid';

  @override
  String get statusUnknown => 'Onbekend';

  @override
  String get statusInSync => 'Op orde';

  @override
  String get statusCheckingFiles => 'Controleren';

  @override
  String get statusOutOfSync => 'Verplaatsen nodig';

  @override
  String get statusMovingFiles => 'Verplaatsen';

  @override
  String get statusFilesMissing => 'Bestanden kwijt';

  @override
  String get statusMoveCancelled => 'Geannuleerd';

  @override
  String get statusMoveFailed => 'Mislukt';

  @override
  String get timeNeverSynced => 'Nog niet gesynchroniseerd';

  @override
  String get timeJustNow => 'Zojuist';

  @override
  String timeMinutesAgo(int count) {
    return '${count}m geleden';
  }

  @override
  String timeHoursAgo(int count) {
    return '${count}u geleden';
  }

  @override
  String timeDaysAgo(int count) {
    return '${count}d geleden';
  }

  @override
  String get timeEarlier => 'Eerder';

  @override
  String get timeToday => 'Vandaag';

  @override
  String get timeYesterday => 'Gisteren';

  @override
  String get homeTabDevices => 'Apparaten';

  @override
  String get homeTabFeed => 'Activiteit';

  @override
  String get homeTabFolders => 'Mappen';

  @override
  String get homeTitleDevices => 'Apparaten';

  @override
  String get homeTitleSync => 'ORCSync';

  @override
  String get homeTitleFolders => 'Mappen';

  @override
  String get homeStarting => 'ORCSync starten…';

  @override
  String get homePairDevice => 'Koppelen';

  @override
  String get homeNewSync => 'Versturen';

  @override
  String homeDirectLinkBanner(String detail) {
    return 'Direct Link actief • $detail';
  }

  @override
  String get homeStartupFolderTitle => 'Kies een opslagmap';

  @override
  String get homeStartupFolderBody =>
      'Kies waar ontvangen bestanden worden opgeslagen (bijvoorbeeld Download/ORCSync) zodat inkomende syncs direct werken.';

  @override
  String get homeStartupFolderGrant => 'Map kiezen';

  @override
  String homeStartupFolderSaved(String path) {
    return 'Standaardmap ingesteld op $path';
  }

  @override
  String errorPeerUnavailableTitle(String peer) {
    return 'Kan $peer niet bereiken';
  }

  @override
  String get errorPeerUnavailableDetail =>
      'Controleer of beide apparaten op hetzelfde Wi-Fi-netwerk zitten.';

  @override
  String get errorRemotePermissionTitle => 'Geen schrijftoegang op doelmap';

  @override
  String errorRemotePermissionDetail(String peer, String message) {
    return 'ORCSync op $peer kon niet schrijven naar de doelmap ($message).';
  }

  @override
  String get errorFolderAccessTitle => 'Maptoegang nodig';

  @override
  String errorFolderAccessDetail(String folder) {
    return 'ORCSync heeft geen toegang meer tot $folder.';
  }

  @override
  String get errorRegrantAccess => 'Toegang herstellen';

  @override
  String get errorRemoteUnavailableTitle => 'Doelmap niet beschikbaar';

  @override
  String errorRemoteUnavailableDetail(String peer) {
    return 'De doelmap op $peer is nu niet beschikbaar.';
  }

  @override
  String get errorFolderUnavailableTitle => 'Map niet beschikbaar';

  @override
  String errorFolderUnavailableDetail(String folder) {
    return '$folder is nu niet beschikbaar.';
  }

  @override
  String get errorStorageFullTitle => 'Opslag vol';

  @override
  String get errorStorageFullDetail =>
      'Niet genoeg vrije ruimte om door te gaan.';

  @override
  String get errorCheckStorage => 'Opslag bekijken';

  @override
  String get errorOutOfDateTitle => 'Sync-regel verouderd';

  @override
  String errorOutOfDateDetail(String peer) {
    return 'Deze sync komt niet meer overeen met de instellingen van $peer.';
  }

  @override
  String get errorIntegrityTitle => 'Controle mislukt';

  @override
  String get errorIntegrityDetail =>
      'Een bestand kwam niet door de controle en is niet opgeslagen.';

  @override
  String get errorUnsupportedTitle => 'Optie niet ondersteund';

  @override
  String errorUnsupportedDetail(String peer) {
    return '$peer ondersteunt een van de gekozen opties niet.';
  }

  @override
  String get errorAdjustOptions => 'Opties aanpassen';

  @override
  String get errorRevokedTitle => 'Sync gestopt';

  @override
  String errorRevokedDetail(String peer) {
    return 'Deze sync is definitief gestopt op $peer.';
  }

  @override
  String get errorValidationTitle => 'Ongeldige invoer';

  @override
  String get errorGenericTitle => 'Er ging iets mis';

  @override
  String get errorActionFailedTitle => 'Actie mislukt';

  @override
  String get errorDeviceUnreachable => 'Apparaat niet bereikbaar';

  @override
  String get securityCodeLabel => 'Beveiligingscode';

  @override
  String get securityCodeTapFull => 'Tik om volledige code te tonen';

  @override
  String get securityCodeCopyFull => 'Volledige code kopiëren';

  @override
  String get securityCodeCopied => 'Beveiligingscode gekopieerd';

  @override
  String get sizeLimitCustomTitle => 'Aangepaste max. bestandsgrootte';

  @override
  String sizeLimitInputLabel(String unit) {
    return 'Grootte ($unit)';
  }

  @override
  String get sizeLimitHintGb => 'bijv. 25';

  @override
  String get sizeLimitHintMb => 'bijv. 750';

  @override
  String sizeLimitCustomSelected(String size) {
    return 'Aangepast ($size)';
  }

  @override
  String get sizeLimitNoLimit => 'Geen limiet';

  @override
  String sizeLimitMax(String size) {
    return 'Max. $size';
  }

  @override
  String get collisionSectionTitle => 'Bestanden met dezelfde naam';

  @override
  String get collisionSectionSubtitle =>
      'Kies hoe bijgewerkte bestanden hier worden opgeslagen.';

  @override
  String get collisionReplaceTitle => 'Bestaand bestand vervangen';

  @override
  String get collisionReplaceSubtitle =>
      'Standaard • Werkt de gesynchroniseerde kopie bij. Lokaal bewerkte bestanden blijven ongemoeid.';

  @override
  String get collisionRenameTitle => 'Nieuwste behouden, oude met datum';

  @override
  String get collisionRenameSubtitle =>
      'De nieuwste versie houdt de oorspronkelijke naam; de oude krijgt een datum.';

  @override
  String get collisionAddTitle => 'Beide bewaren (datum op nieuw)';

  @override
  String get collisionAddSubtitle =>
      'Het bestaande bestand blijft ongewijzigd; de nieuwe kopie krijgt een datum.';

  @override
  String collisionPreviewAdd(String filename, String stamped) {
    return 'Bestaand: $filename  •  Nieuw: $stamped';
  }

  @override
  String collisionPreviewRename(String filename, String stamped) {
    return 'Nieuwste: $filename  •  Vorige: $stamped';
  }

  @override
  String collisionPreviewReplace(String filename) {
    return 'Nieuwste overschrijft kopie: $filename';
  }

  @override
  String get cycleLoopBlockedTitle => 'Synchronisatielus voorkomen';

  @override
  String cycleLoopSendingBody(String syncLabel, String peer) {
    return 'Deze map ontvangt al \"$syncLabel\" van $peer. Terugsturen veroorzaakt een lus — kies een andere map.';
  }

  @override
  String cycleLoopReceivingBody(String syncLabel, String peer) {
    return 'Deze map verstuurt al \"$syncLabel\" naar $peer. Hier opslaan veroorzaakt een lus — kies een andere map.';
  }

  @override
  String get cycleRelayTitle => 'Doorsturen naar een ander apparaat';

  @override
  String cycleRelayBody(String syncLabel, String peer) {
    return 'Deze map ontvangt al \"$syncLabel\" van $peer. Delen met een ander apparaat kan prima — ORCSync voorkomt lussen automatisch.';
  }

  @override
  String get cycleAnotherSync => 'een andere sync';

  @override
  String get cycleAnotherDevice => 'een ander apparaat';

  @override
  String get presetKeepFoldersName => 'Mappen behouden';

  @override
  String get presetKeepFoldersSub => 'Originele mappen';

  @override
  String get presetByDateName => 'Op datum';

  @override
  String get presetByDateSub => 'Jaar / Maand';

  @override
  String get presetTypeDateName => 'Type & datum';

  @override
  String get presetTypeDateSub => 'PHOTO / 2026-11';

  @override
  String get presetSenderDateName => 'Afzender & datum';

  @override
  String get presetSenderDateSub => 'Apparaat / Maand';

  @override
  String get incomingSaveDestination => 'Opslaan in';

  @override
  String get incomingChooseFolder => 'Map kiezen';

  @override
  String get incomingAndroidPickHint =>
      'Kies een map op dit apparaat (zoals Download/ORCSync) zodat bestanden zichtbaar blijven in je bestandsbeheer.';

  @override
  String get incomingAppPrivateNotice =>
      'Opgeslagen in app-interne opslag (niet zichtbaar in bestandsbeheer).';

  @override
  String get incomingMoveToShared => 'Verplaats naar gedeelde map';

  @override
  String get incomingSetDefault =>
      'Als standaardmap gebruiken voor nieuwe syncs';

  @override
  String get incomingSelectFolderHint => 'Kies een map…';

  @override
  String get incomingOtherFolder => 'Andere map…';

  @override
  String get incomingOrganizeFiles => 'Bestanden sorteren';

  @override
  String get incomingCustomLayout => 'Aangepast';

  @override
  String get incomingCustomize => 'Aanpassen…';

  @override
  String get incomingCustomActiveHint =>
      'Aangepaste indeling actief. Tik op een preset om te wisselen.';

  @override
  String get incomingTemplateIssue => 'Fout in mappatroon';

  @override
  String get incomingExampleFile => 'Voorbeeldpad';

  @override
  String get incomingPrivacyNote =>
      'Je opslagmap en indeling blijven privé op dit apparaat.';

  @override
  String get incomingUnlimitedSize => 'Onbeperkte grootte';

  @override
  String get incomingSharingPreview => 'Indeling gedeeld';

  @override
  String get incomingLayoutPrivate => 'Indeling privé';

  @override
  String get incomingMaxAcceptedSize => 'Max. bestandsgrootte';

  @override
  String get incomingSharePreviewTitle => 'Mapindeling delen met afzender';

  @override
  String get incomingSharePreviewSubtitle => 'Staat standaard uit.';

  @override
  String get transferSending => 'Verzenden';

  @override
  String get transferReceiving => 'Ontvangen';

  @override
  String transferHeader(
    String direction,
    int current,
    int total,
    String bytes,
  ) {
    return '$direction • $current / $total bestanden • $bytes';
  }

  @override
  String transferVerifyingFile(String fileName) {
    return 'Controleren van $fileName…';
  }

  @override
  String transferLiveCounterReceiving(int done, int total) {
    return 'Ontvangen: $done van $total bestanden';
  }

  @override
  String transferLiveCounterSending(int done, int total) {
    return 'Verzenden: $done van $total bestanden';
  }

  @override
  String get transferReceivingEllipsis => 'Bestanden ontvangen…';

  @override
  String get transferSendingEllipsis => 'Bestanden verzenden…';

  @override
  String get transferringEllipsis => 'Overdragen…';

  @override
  String migrationMovingBanner(
    String name,
    int moved,
    int total,
    String missingPart,
  ) {
    return 'Bestanden verplaatsen voor \"$name\" • $moved / $total$missingPart';
  }

  @override
  String migrationMissingSuffix(int count) {
    return ' • $count niet gevonden';
  }

  @override
  String migrationCheckingBanner(String name) {
    return 'Bestanden controleren voor \"$name\"…';
  }

  @override
  String migrationPartialMissingBanner(String name, int moved, int missing) {
    return 'Niet alle bestanden gevonden voor \"$name\" — $moved verplaatst, $missing niet gevonden';
  }

  @override
  String migrationFailedBanner(String name) {
    return 'Kon bestanden voor \"$name\" niet volledig verplaatsen';
  }

  @override
  String migrationOutOfSyncBanner(String name) {
    return 'Doelmap gewijzigd voor \"$name\" — bestanden moeten worden verplaatst';
  }

  @override
  String get migrationReorganize => 'Verplaatsen';

  @override
  String get migrationCardTitle => 'Opgeslagen bestanden';

  @override
  String migrationMovingProgress(int moved, int total) {
    return 'Bestanden verplaatsen • $moved / $total';
  }

  @override
  String get migrationChecking => 'Opgeslagen bestanden controleren…';

  @override
  String migrationMovingFile(String fileName) {
    return '$fileName verplaatsen…';
  }

  @override
  String migrationAllInPlace(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Alle $count opgeslagen bestanden staan op hun plek.',
      one: 'Het opgeslagen bestand staat op zijn plek.',
    );
    return '$_temp0';
  }

  @override
  String migrationMissingSummary(int moved, int missing) {
    return '$moved verplaatst, $missing niet op dit apparaat gevonden.';
  }

  @override
  String migrationMetricInPlace(int count) {
    return 'Op plek: $count';
  }

  @override
  String migrationMetricMoved(int count) {
    return 'Verplaatst: $count';
  }

  @override
  String migrationMetricRenamed(int count) {
    return 'Hernoemd tegen overschrijven: $count';
  }

  @override
  String migrationMetricMissing(int count) {
    return 'Niet gevonden: $count';
  }

  @override
  String migrationMetricSkipped(int count) {
    return 'Overgeslagen (geen datum): $count';
  }

  @override
  String migrationConflictNote(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count bestanden zijn hernoemd om bestaande bestanden niet te overschrijven.',
      one: '1 bestand is hernoemd om een bestaand bestand niet te overschrijven.',
    );
    return '$_temp0';
  }

  @override
  String get migrationIdleHint =>
      'Controleer of opgeslagen bestanden bij je huidige map en indeling passen.';

  @override
  String get migrationCancelMove => 'Annuleren';

  @override
  String get migrationCheckReorganize => 'Controleren & verplaatsen';

  @override
  String migrationRefreshingFrom(String peer) {
    return 'Opvragen bij $peer…';
  }

  @override
  String migrationRequestRefreshFrom(String peer) {
    return 'Opnieuw vragen bij $peer';
  }

  @override
  String get migrationAcknowledgeDismiss => 'Begrepen & sluiten';

  @override
  String get migrationRefreshUnavailable =>
      'Opnieuw ophalen is niet beschikbaar voor \'Alleen nieuwe bestanden\'.';

  @override
  String migrationRefreshQueued(String peer, int count) {
    return 'In wachtrij voor $peer ($count ontbrekend) — start bij herverbinding.';
  }

  @override
  String migrationRefreshInProgress(String peer, int restored, int total) {
    return 'Herstellen vanaf $peer • $restored / $total…';
  }

  @override
  String migrationRefreshDone(int count, String peer) {
    return 'Alle $count ontbrekende bestanden hersteld vanaf $peer.';
  }

  @override
  String migrationRefreshPartial(
    int restored,
    int total,
    int unavailable,
    String peer,
  ) {
    return '$restored van $total hersteld • $unavailable gewijzigd of verwijderd op $peer.';
  }

  @override
  String get migrationRefreshCancelled => 'Herstellen geannuleerd.';

  @override
  String get migrationRefreshFailed => 'Herstellen mislukt.';

  @override
  String get feedPillOneTime => 'Eenmalige overdracht';

  @override
  String get feedPillShareRequest => 'Deelverzoek';

  @override
  String get feedPillMissingFiles => 'Bestanden kwijt';

  @override
  String get feedPillReceiveError => 'Ontvangstfout';

  @override
  String get feedPillSendError => 'Verzendfout';

  @override
  String get feedReviewAccept => 'Bekijken & accepteren';

  @override
  String get feedRetryNow => 'Opnieuw proberen';

  @override
  String get feedAcknowledge => 'Begrepen';

  @override
  String get feedRefreshFromSender => 'Opnieuw opvragen';

  @override
  String feedMoreFiles(String files, int extra) {
    return '$files + $extra meer';
  }

  @override
  String get iconLabelFolders => 'Mappen';

  @override
  String get iconLabelCalendar => 'Kalender';

  @override
  String get iconLabelMedia => 'Media';

  @override
  String get iconLabelPeople => 'Mensen';

  @override
  String get iconLabelCamera => 'Camera';

  @override
  String get iconLabelVideo => 'Video';

  @override
  String get iconLabelAudio => 'Audio';

  @override
  String get iconLabelDocuments => 'Documenten';

  @override
  String get iconLabelStorage => 'Opslag';

  @override
  String get iconLabelFavorite => 'Favoriet';

  @override
  String get iconLabelHome => 'Thuis';

  @override
  String get iconLabelWork => 'Werk';

  @override
  String get iconLabelFamily => 'Familie';

  @override
  String get iconLabelDrive => 'Schijf';

  @override
  String get tokenTipCategory => 'Bestandstype';

  @override
  String get tokenTipYear => 'Jaar';

  @override
  String get tokenTipMonth => 'Maand';

  @override
  String get tokenTipDay => 'Dag';

  @override
  String get tokenTipYearMonth => 'Jaar-Maand';

  @override
  String get tokenTipRelDir => 'Originele map';

  @override
  String get tokenTipFilename => 'Volledige bestandsnaam';

  @override
  String get tokenTipStem => 'Naam zonder extensie';

  @override
  String get tokenTipExt => 'Extensie';

  @override
  String get tokenTipPeerName => 'Afzender';

  @override
  String get tokenTipPeerId => 'Afzender-ID';

  @override
  String get tokenTipSyncName => 'Sync-naam';

  @override
  String get tokenTipSyncId => 'Sync-ID';

  @override
  String get tokenTipDigest => 'Korte unieke ID';

  @override
  String devicesConnectedDirectly(String peer) {
    return 'Direct verbonden met $peer';
  }

  @override
  String devicesDeleteAllTitle(String peer) {
    return '$peer en alle syncs verwijderen?';
  }

  @override
  String devicesRemoveTitle(String peer) {
    return '$peer verwijderen?';
  }

  @override
  String devicesDeleteAllBody(String peer, int incoming, int sending) {
    return '$peer en bijbehorende syncs verwijderen ($incoming inkomend, $sending uitgaand)?\n\nOpgeslagen bestanden worden nooit gewist en je kunt later opnieuw koppelen.';
  }

  @override
  String get devicesRemoveRevokedBody =>
      'Dit apparaat uit je lijst verwijderen? Opgeslagen bestanden worden nooit gewist en je kunt later opnieuw koppelen.';

  @override
  String get devicesDeleteAllConfirm => 'Apparaat & syncs verwijderen';

  @override
  String get devicesRemoveConfirm => 'Apparaat verwijderen';

  @override
  String devicesDeletedSnack(String peer) {
    return '$peer en alle syncs verwijderd';
  }

  @override
  String devicesRemovedSnack(String peer) {
    return '$peer verwijderd';
  }

  @override
  String get devicesNoneNearby =>
      'Geen ORCSync-apparaten gevonden op dit netwerk';

  @override
  String devicesFoundNearby(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count apparaten gevonden — verbinding controleren…',
      one: '1 apparaat gevonden — verbinding controleren…',
    );
    return '$_temp0';
  }

  @override
  String get devicesAppPrivateSnack =>
      'Bestanden staan in app-interne opslag. Open deze sync om ze naar een gedeelde map te verplaatsen.';

  @override
  String devicesSyncUpToDate(String name) {
    return '\"$name\" is bijgewerkt';
  }

  @override
  String devicesSyncedFiles(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bestanden gesynchroniseerd voor \"$name\"',
      one: '1 bestand gesynchroniseerd voor \"$name\"',
    );
    return '$_temp0';
  }

  @override
  String get devicesTrustRemoved => 'Vertrouwen ingetrokken';

  @override
  String get devicesNoSyncRulesYet => 'Nog geen syncs';

  @override
  String devicesReceivingCount(int count) {
    return '$count ontvangend';
  }

  @override
  String devicesSendingCount(int count) {
    return '$count verzendend';
  }

  @override
  String get devicesEmptyTitle => 'Nog geen gekoppelde apparaten';

  @override
  String get devicesEmptySubtitle =>
      'Koppel een andere telefoon of computer op je netwerk om mappen te delen.';

  @override
  String get devicesFindOnNetwork => 'Zoek op netwerk';

  @override
  String devicesWantsToPair(String peer) {
    return '$peer wil koppelen';
  }

  @override
  String devicesPairCode(String code) {
    return 'Code: $code';
  }

  @override
  String get devicesSectionTrusted => 'VERTROUWDE APPARATEN';

  @override
  String get devicesSectionNearby => 'APPARATEN IN DE BUURT';

  @override
  String get devicesConnectDirect => 'Direct verbinden';

  @override
  String get devicesTrustRevokedNoRules =>
      'Vertrouwen ingetrokken — synchronisatie gestopt.';

  @override
  String devicesNoActiveRulesWith(String peer) {
    return 'Nog geen actieve syncs met $peer.';
  }

  @override
  String get devicesDeviceInfo => 'Apparaatinfo';

  @override
  String get devicesSendFiles => 'Bestanden sturen';

  @override
  String get devicesShareFolder => 'Map delen';

  @override
  String get devicesWaitingApproval => 'Wacht op goedkeuring';

  @override
  String devicesPausedFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Gepauzeerd • $count bestanden',
      one: 'Gepauzeerd • 1 bestand',
    );
    return '$_temp0';
  }

  @override
  String devicesFailedReceived(int failed, int committed) {
    return '$failed mislukt • $committed ontvangen';
  }

  @override
  String devicesFailedSent(int failed, int committed) {
    return '$failed mislukt • $committed verzonden';
  }

  @override
  String devicesFilesReceived(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bestanden ontvangen',
      one: '1 bestand ontvangen',
    );
    return '$_temp0';
  }

  @override
  String devicesFilesSent(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bestanden verzonden',
      one: '1 bestand verzonden',
    );
    return '$_temp0';
  }

  @override
  String devicesSwitchPause(String name) {
    return '$name pauzeren';
  }

  @override
  String devicesSwitchResume(String name) {
    return '$name hervatten';
  }

  @override
  String get deviceDetailTitle => 'Apparaat';

  @override
  String get deviceDetailNotFound => 'Apparaat niet gevonden';

  @override
  String get deviceDetailNotFoundSub => 'Dit apparaat is mogelijk verwijderd.';

  @override
  String get deviceDetailEditAliasTitle => 'Apparaatnaam aanpassen';

  @override
  String deviceDetailEditAliasBody(String name) {
    return 'Geef \"$name\" een lokale naam op dit apparaat (laat leeg om te resetten).';
  }

  @override
  String get deviceDetailAliasLabel => 'Bijnaam';

  @override
  String deviceDetailAliasUpdated(String name) {
    return 'Hernoemd naar \"$name\"';
  }

  @override
  String deviceDetailAliasCleared(String name) {
    return 'Bijnaam gewist — terug naar \"$name\"';
  }

  @override
  String get deviceDetailReorgTitle => 'Opgeslagen bestanden verplaatsen?';

  @override
  String deviceDetailReorgBody(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count inkomende syncs gebruiken deze apparaatnaam in de mapindeling.',
      one: '1 inkomende sync gebruikt deze apparaatnaam in de mapindeling.',
    );
    return '$_temp0\n\nAlleen voor nieuwe bestanden gebruiken, of ook bestaande bestanden verplaatsen?';
  }

  @override
  String get deviceDetailFutureOnly => 'Alleen nieuwe bestanden';

  @override
  String get deviceDetailReorgConfirm => 'Bestanden verplaatsen';

  @override
  String deviceDetailReorgPartial(int started, int failed) {
    return '$started syncs worden gecontroleerd ($failed niet gestart)';
  }

  @override
  String get deviceDetailReorgFailed => 'Kon verplaatsen niet starten';

  @override
  String get deviceDetailReorgStarted =>
      'Opgeslagen bestanden controleren voor nieuwe naam…';

  @override
  String get deviceDetailAddressTitle => 'Handmatig netwerkadres';

  @override
  String get deviceDetailAddressLabel => 'Adres (IP:Poort)';

  @override
  String deviceDetailAddressUpdated(String peer) {
    return 'Adres bijgewerkt voor $peer';
  }

  @override
  String deviceDetailRevokeTitle(String peer) {
    return 'Vertrouwen intrekken voor $peer?';
  }

  @override
  String get deviceDetailRevokeBody =>
      'Synchronisatie stopt totdat je opnieuw koppelt. Opgeslagen bestanden worden nooit gewist.';

  @override
  String get deviceDetailRevokeButton => 'Vertrouwen intrekken';

  @override
  String deviceDetailRevokedSnack(String peer) {
    return 'Vertrouwen ingetrokken voor $peer';
  }

  @override
  String get deviceDetailConnectedDirect => 'Verbonden via Direct Link';

  @override
  String get deviceDetailConnectedWifi => 'Verbonden via Wi-Fi';

  @override
  String get deviceDetailCheckingConn => 'Verbinding controleren…';

  @override
  String get deviceDetailOfflineStatus => 'Nu niet bereikbaar';

  @override
  String get deviceDetailRevokedStatus =>
      'Ingetrokken • Verbindingen geblokkeerd';

  @override
  String get deviceDetailSectionIdentity => 'Identiteit';

  @override
  String deviceDetailOriginalName(String name) {
    return 'Apparaatnaam: $name';
  }

  @override
  String get deviceDetailEditNickname => 'Bijnaam bewerken';

  @override
  String get deviceDetailSetNickname => 'Bijnaam instellen';

  @override
  String get deviceDetailClearNickname => 'Bijnaam wissen';

  @override
  String deviceDetailPairedAt(String date) {
    return 'Gekoppeld: $date';
  }

  @override
  String get deviceDetailSectionConnectivity => 'Verbinding';

  @override
  String get deviceDetailNoAddress => 'Geen adres opgeslagen';

  @override
  String deviceDetailFreeStorage(String size) {
    return '$size vrije ruimte';
  }

  @override
  String deviceDetailFirewallWarn(String endpoint, String peer) {
    return 'Gevonden op Wi-Fi ($endpoint), maar verbinden lukte niet. Controleer de firewall op $peer.';
  }

  @override
  String get deviceDetailLocalNetwork => 'lokaal netwerk';

  @override
  String get deviceDetailCheckNow => 'Nu testen';

  @override
  String get deviceDetailEditAddress => 'Handmatig adres';

  @override
  String get deviceDetailHostDirect => 'Direct Link starten';

  @override
  String get deviceDetailScanDirect => 'Direct QR scannen';

  @override
  String deviceDetailSectionFolders(String peer) {
    return 'Gedeelde mappen met $peer';
  }

  @override
  String deviceDetailNoFolders(String peer) {
    return 'Nog geen gedeelde mappen met $peer.';
  }

  @override
  String deviceDetailSendOnceTo(String peer) {
    return 'Eenmalig bestanden sturen naar $peer';
  }

  @override
  String deviceDetailShareWith(String peer) {
    return 'Map delen met $peer';
  }

  @override
  String get deviceDetailSectionTrust => 'Vertrouwen & beveiliging';

  @override
  String get deviceDetailRevokedCardTitle => 'Ingetrokken apparaat';

  @override
  String get deviceDetailRevokeCardTitle => 'Vertrouwen intrekken';

  @override
  String get deviceDetailRevokedCardBody =>
      'Verwijder dit apparaat en bijbehorende syncs. Opgeslagen bestanden worden nooit gewist.';

  @override
  String get deviceDetailRevokeCardBody =>
      'Stopt alle syncs met dit apparaat. Opgeslagen bestanden worden nooit gewist.';

  @override
  String deviceDetailRuleSubtitle(String state, String files) {
    return '$state • $files';
  }

  @override
  String get pairTitle => 'Apparaat koppelen';

  @override
  String pairPairedWith(String peer) {
    return 'Gekoppeld met $peer!';
  }

  @override
  String pairDeclinedFrom(String peer) {
    return 'Koppelverzoek van $peer geweigerd';
  }

  @override
  String get pairDirectAndroidOnly =>
      'Direct Link QR-codes werken alleen op Android.';

  @override
  String get pairOwnCodeError =>
      'Dit is de code van dit apparaat. Scan of plak de code van het andere apparaat.';

  @override
  String get pairInvalidCode => 'Ongeldige uitnodigingscode.';

  @override
  String pairConnectedDirect(String peer) {
    return 'Direct verbonden met $peer!';
  }

  @override
  String pairDirectWarning(String peer, String warning) {
    return 'Gekoppeld met $peer, maar Direct Link mislukte: $warning';
  }

  @override
  String pairPairedAndDirect(String peer) {
    return 'Gekoppeld & direct verbonden met $peer!';
  }

  @override
  String pairPeerDeclined(String peer) {
    return '$peer weigerde het koppelverzoek';
  }

  @override
  String get pairSessionExpired => 'Koppelcode verlopen. Probeer opnieuw.';

  @override
  String get pairClipboardEmpty => 'Klembord is leeg';

  @override
  String get pairScannerUnavailable =>
      'Camerascanner niet beschikbaar. Plak de code hieronder.';

  @override
  String pairConfirmCode(String peer) {
    return 'Controleer of deze 6-cijferige code overeenkomt op $peer:';
  }

  @override
  String get pairScannedQrCode => 'Je QR-code is gescand. Beveiligingscode:';

  @override
  String get pairCodesMatchTrust => 'Codes gelijk — Vertrouwen';

  @override
  String get pairTrustDevice => 'Apparaat vertrouwen';

  @override
  String get pairTabShowQr => 'Mijn QR';

  @override
  String get pairTabAddDevice => 'Toevoegen';

  @override
  String get pairPreparingTitle => 'Code voorbereiden…';

  @override
  String get pairPreparingSub => 'Netwerkservice starten…';

  @override
  String get pairQrCaption =>
      'Scan op je andere apparaat en tik hier op Vertrouwen';

  @override
  String get pairQrCaptionSimple => 'Scan of plak op je andere apparaat';

  @override
  String get pairMySecurityCode => 'Mijn beveiligingscode';

  @override
  String get pairInviteCopied => 'Uitnodigingscode gekopieerd';

  @override
  String get pairCopyInvite => 'Code kopiëren';

  @override
  String get pairRefreshQrTooltip => 'QR-code vernieuwen';

  @override
  String get pairQrHelper =>
      'Na het scannen verschijnt bovenaan een melding om te vertrouwen.';

  @override
  String pairSuccessBanner(String peer) {
    return 'Gekoppeld met $peer! Je kunt direct beginnen met delen.';
  }

  @override
  String pairVerifyWith(String peer) {
    return 'Controleer code met $peer';
  }

  @override
  String pairWaitingForTrust(String peer) {
    return 'Wachten tot $peer op Vertrouwen tikt…';
  }

  @override
  String get pairVerifyBothScreens =>
      'Controleer of beide schermen deze code tonen:';

  @override
  String get pairScanQrButton => 'QR-code scannen';

  @override
  String get pairNearbyTitle => 'In de buurt op Wi-Fi';

  @override
  String get pairNoNearby =>
      'Geen apparaten gevonden op Wi-Fi. Tik op Zoeken of gebruik een QR of code.';

  @override
  String get pairPasteSectionTitle => 'Uitnodigingscode plakken';

  @override
  String get pairPasteHint => 'Plak uitnodigingscode hier';

  @override
  String get pairVerifyIdentityTitle => 'Apparaat verifiëren';

  @override
  String get pairNoAddress => 'Geen adres';

  @override
  String pairCheckMatchesOn(String peer) {
    return 'Controleer of dit klopt op $peer';
  }

  @override
  String get directLinkActiveSnack =>
      'Direct Link actief — klaar voor een andere telefoon';

  @override
  String get directLinkEndedSnack => 'Direct Link gestopt';

  @override
  String directLinkPairedSnack(String peer) {
    return 'Gekoppeld met $peer via Direct Link!';
  }

  @override
  String directLinkConnectedSnack(String peer) {
    return 'Verbonden met $peer';
  }

  @override
  String get directLinkInvalidQr =>
      'Geen Direct Link QR-code. Scan de QR onder Direct Link starten op de andere telefoon.';

  @override
  String directLinkSetupFailed(String peer, String warning) {
    return 'Gekoppeld met $peer, maar Direct Link mislukte: $warning';
  }

  @override
  String get directLinkQrExpired =>
      'QR-code verlopen. Vernieuw de QR op de andere telefoon en probeer opnieuw.';

  @override
  String get directLinkTabHost => 'Starten';

  @override
  String get directLinkTabJoin => 'Verbinden';

  @override
  String get directLinkIntroTitle =>
      'Deel van telefoon naar telefoon zonder Wi-Fi';

  @override
  String get directLinkIntroBody =>
      'Start een directe privéverbinding. Gekoppelde telefoons verbinden in 1 tik; nieuwe telefoons scannen de QR eenmalig.';

  @override
  String get directLinkStarting => 'Direct Link starten…';

  @override
  String get directLinkStart => 'Direct Link starten';

  @override
  String directLinkConnectedPeer(String peer) {
    return 'Verbonden • $peer';
  }

  @override
  String directLinkConnectedCount(String devices) {
    return 'Verbonden • $devices';
  }

  @override
  String get directLinkWaiting => 'Direct Link actief • Wachten op telefoon…';

  @override
  String directLinkIdleNote(String ssid) {
    return '$ssid • Stopt automatisch na 10 min inactiviteit';
  }

  @override
  String get directLinkNewDeviceQr => 'Nieuw apparaat? Scan deze QR';

  @override
  String get directLinkPairedTapHint =>
      'Gekoppelde telefoons kunnen direct tikken op Direct verbinden zonder scannen.';

  @override
  String get directLinkRefreshQr => 'QR vernieuwen';

  @override
  String get directLinkEndButton => 'Direct Link stoppen';

  @override
  String directLinkConnectedTo(String peer) {
    return 'Verbonden met $peer';
  }

  @override
  String get directLinkHostFallback => 'Host';

  @override
  String get directLinkReadyHint =>
      'Ga naar Activiteit of Mappen om bestanden te delen.';

  @override
  String get directLinkQuickReconnect => 'Snel herverbinden';

  @override
  String get directLinkReconnectHint =>
      'Start Direct Link op de andere telefoon en tik hier op Direct verbinden.';

  @override
  String get directLinkScanTitle => 'Direct Link QR scannen';

  @override
  String get directLinkOrJoinQr => 'Of koppel een nieuw apparaat via QR';

  @override
  String get directLinkScanBody =>
      'Scan de QR onder Direct Link starten op de andere telefoon.';

  @override
  String get directLinkScanButton => 'Direct Link QR scannen';

  @override
  String get directLinkHideManual => 'Handmatige invoer verbergen';

  @override
  String get directLinkShowManual => 'Code handmatig invoeren';

  @override
  String get directLinkCodeLabel => 'Direct Link-code';

  @override
  String get directLinkCodeHint => 'Plak Direct Link-code';

  @override
  String get directLinkJoinWithCode => 'Verbinden met code';

  @override
  String syncSyncedWithBytes(int count, String bytes) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bestanden gesynchroniseerd ($bytes)',
      one: '1 bestand gesynchroniseerd ($bytes)',
    );
    return '$_temp0';
  }

  @override
  String syncSyncedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count bestanden gesynchroniseerd',
      one: '1 bestand gesynchroniseerd',
    );
    return '$_temp0';
  }

  @override
  String syncDeclinedSnack(String name) {
    return '\"$name\" geweigerd';
  }

  @override
  String get syncMissingCleared => 'Melding gesloten.';

  @override
  String get syncNoticeDismissed => 'Melding gesloten.';

  @override
  String syncRequestedMissing(String peer) {
    return 'Ontbrekende bestanden opgevraagd bij $peer';
  }

  @override
  String get syncFilterAll => 'Alle activiteit';

  @override
  String syncFilterAttention(int count) {
    return 'Aandacht nodig ($count)';
  }

  @override
  String get syncTransferFallback => 'Overdracht';

  @override
  String syncWantsToShare(String peer, String name) {
    return '$peer wil \"$name\" delen';
  }

  @override
  String get syncMovingFilesSnack =>
      'Opgeslagen bestanden verplaatsen naar de nieuwe map…';

  @override
  String get syncLoadEarlier => 'Eerdere activiteit laden';

  @override
  String get syncEmptyAttentionTitle => 'Niets vraagt aandacht';

  @override
  String get syncEmptyActivityTitle => 'Nog geen activiteit';

  @override
  String get syncEmptyAttentionSub => 'Alles is bijgewerkt.';

  @override
  String get syncEmptyNoPeersSub =>
      'Koppel eerst een ander apparaat op je netwerk en kies daarna een map.';

  @override
  String get syncEmptyNoRulesSub =>
      'Maak een sync aan om bestanden direct tussen je apparaten te delen.';

  @override
  String get syncShowAllActivity => 'Toon alle activiteit';

  @override
  String get syncPairADevice => 'Apparaat koppelen';

  @override
  String get syncCreateFirst => 'Eerste sync maken';

  @override
  String foldersMovingSnack(String name, String path) {
    return '\"$name\" verplaatsen naar $path…';
  }

  @override
  String get foldersAppPrivateTitle => 'Opgeslagen in app-interne opslag';

  @override
  String get foldersAppPrivateBody =>
      'Bestandsbeheerders kunnen niet in app-interne opslag kijken. Verplaats deze sync naar een gedeelde map (zoals Download/ORCSync) om je bestanden direct te openen.';

  @override
  String foldersUpToDateDevices(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Map is bijgewerkt op $count apparaten',
      one: 'Map is bijgewerkt op 1 apparaat',
    );
    return '$_temp0';
  }

  @override
  String foldersSyncedDevices(String files, String devices) {
    return '$files gesynchroniseerd naar $devices';
  }

  @override
  String get foldersMixedFilters => 'Gemengde bestandsfilters';

  @override
  String foldersFilterAll(int count) {
    return 'Alle ($count)';
  }

  @override
  String foldersFilterReceiving(int count) {
    return 'Ontvangen ($count)';
  }

  @override
  String foldersFilterSending(int count) {
    return 'Verzenden ($count)';
  }

  @override
  String get foldersEmptyTitle => 'Nog geen gedeelde mappen';

  @override
  String get foldersEmptySub =>
      'Deel een map of accepteer een verzoek van een gekoppeld apparaat.';

  @override
  String foldersFailedSynced(int failed, int committed) {
    return '$failed mislukt • $committed gesynchroniseerd';
  }

  @override
  String foldersFilesSynced(String files) {
    return '$files gesynchroniseerd';
  }

  @override
  String foldersViewDevice(String peer) {
    return '$peer bekijken';
  }

  @override
  String get foldersAppPrivatePill => 'App-interne opslag';

  @override
  String foldersMissingLocalPill(int count) {
    return '$count bestanden niet gevonden';
  }

  @override
  String get foldersOutOfSyncPill => 'Verplaatsen nodig';

  @override
  String get wizardAddFolderTitle => 'Map toevoegen';

  @override
  String get wizardFolderLabel => 'Naam';

  @override
  String get wizardDefaultFolderLabel => 'Foto\'s';

  @override
  String get wizardFolderPath => 'Mappad';

  @override
  String get wizardAddFileTitle => 'Bestand toevoegen';

  @override
  String get wizardFilePath => 'Bestandspad';

  @override
  String wizardSentOneTime(String title, String peer) {
    return '\"$title\" verzonden naar $peer';
  }

  @override
  String wizardSavedOneTimeOffline(String title, String peer, String detail) {
    return 'Overdracht \"$title\" opgeslagen, maar $peer was niet bereikbaar ($detail)';
  }

  @override
  String wizardSentInvite(String title, String peer) {
    return 'Uitnodiging \"$title\" verzonden naar $peer';
  }

  @override
  String wizardSavedSyncOffline(String title, String peer, String detail) {
    return 'Sync \"$title\" opgeslagen, maar $peer was niet bereikbaar ($detail)';
  }

  @override
  String get wizardTitleOneTime => 'Eenmalig versturen';

  @override
  String get wizardTitleContinuous => 'Nieuwe sync';

  @override
  String get wizardModeContinuous => 'Verstuur uit';

  @override
  String get wizardModeOneTime => 'Eenmalig';

  @override
  String get wizardModeOneTimeHint => 'Stuur geselecteerde bestanden één keer.';

  @override
  String get wizardModeContinuousHint =>
      'Stuur nieuwe bestanden in een map automatisch.';

  @override
  String get wizardSectionDevice => 'Verzenden naar';

  @override
  String get wizardNoPeersSub => 'Koppel eerst een apparaat.';

  @override
  String get wizardSectionFiles => 'Bestanden';

  @override
  String get wizardChooseFiles => 'Bestanden kiezen';

  @override
  String get wizardAddMore => 'Meer toevoegen';

  @override
  String get wizardNoFilesTitle => 'Geen bestanden gekozen';

  @override
  String get wizardNoFilesSub =>
      'Kies bestanden op dit apparaat om te versturen.';

  @override
  String get wizardRemoveFile => 'Bestand verwijderen';

  @override
  String wizardFilesSelected(String files) {
    return '$files geselecteerd';
  }

  @override
  String get wizardSectionTransferName => 'Naam (optioneel)';

  @override
  String get wizardTransferNameLabel => 'Naam';

  @override
  String get wizardTransferNameHint => 'bijv. Presentatie';

  @override
  String get wizardSectionFolder => 'Bronmap';

  @override
  String get wizardPickFolder => 'Map kiezen';

  @override
  String get wizardNoFoldersTitle => 'Nog geen mappen';

  @override
  String get wizardNoFoldersSub => 'Kies een map op dit apparaat om te delen.';

  @override
  String get wizardSectionSyncName => 'Naam van sync';

  @override
  String get wizardSyncNameHint => 'bijv. Camerafoto\'s';

  @override
  String get wizardSectionWhichFiles => 'Welke bestanden';

  @override
  String get wizardCustomExtLabel => 'Bestandsextensies (optioneel)';

  @override
  String get wizardCustomExtHint =>
      'Leeg voor alle bestanden, of bijv. jpg, png, mp4';

  @override
  String get wizardSectionStartingPoint => 'Startpunt';

  @override
  String get wizardIncludeExisting => 'Bestaand & nieuw';

  @override
  String get wizardNewOnly => 'Alleen nieuwe';

  @override
  String get wizardWhenRenamed => 'Bij hernoemen van een bestand';

  @override
  String get wizardRenameUpdate => 'Hernoemen';

  @override
  String get wizardRenameCopy => 'Kopie bewaren';

  @override
  String get wizardRenameKeep => 'Oude naam houden';

  @override
  String get wizardRenameSummaryUpdate => 'Opgeslagen bestand hernoemen';

  @override
  String get wizardRenameSummaryCopy => 'Hernoemd bestand als kopie opslaan';

  @override
  String get wizardRenameSummaryKeep => 'Originele naam behouden';

  @override
  String get wizardExpiresIn => 'Uitnodiging geldig';

  @override
  String get wizardExpires24h => '24 uur';

  @override
  String get wizardExpires7d => '7 dagen';

  @override
  String get wizardExpires30d => '30 dagen';

  @override
  String get wizardSendInvite => 'Uitnodiging sturen';

  @override
  String get approveDestPathTitle => 'Doelmap';

  @override
  String get approveDestPathLabel => 'Pad naar doelmap';

  @override
  String get approveUseFolder => 'Map gebruiken';

  @override
  String approveSavedPreset(String name) {
    return 'Preset \"$name\" opgeslagen';
  }

  @override
  String get approveChooseFolderFirst =>
      'Kies eerst een doelmap op dit apparaat.';

  @override
  String approveAccepted(String name) {
    return '\"$name\" geaccepteerd.';
  }

  @override
  String approveAcceptedDefaultWarn(String name, String warning) {
    return '\"$name\" geaccepteerd, maar standaardmap kon niet worden opgeslagen ($warning)';
  }

  @override
  String get approveDeclined => 'Verzoek geweigerd';

  @override
  String get approveNoFolderSelected => 'Nog geen map gekozen';

  @override
  String get approveTitleOneTime => 'Inkomende bestanden';

  @override
  String get approveTitleContinuous => 'Inkomend deelverzoek';

  @override
  String get approveAcceptReceive => 'Accepteren & ontvangen';

  @override
  String get approveAcceptStart => 'Accepteren & starten';

  @override
  String approveSentOnceBy(String peer) {
    return 'Eenmalig gestuurd door $peer';
  }

  @override
  String approveSharedBy(String peer) {
    return 'Gedeeld door $peer';
  }

  @override
  String get approveAutoCompletes => 'Voltooit direct na ontvangst';

  @override
  String get approveExistingAndNew => 'Bestaande & nieuwe bestanden';

  @override
  String get contractDestDialogTitle => 'Doelmap';

  @override
  String get contractDestDialogLabel => 'Doelmap (leeg voor standaard)';

  @override
  String get contractEditAliasTitle => 'Sync hernoemen';

  @override
  String contractEditAliasBody(String name) {
    return 'Kies een lokale naam voor \"$name\" (laat leeg om te resetten).';
  }

  @override
  String get contractAliasLabel => 'Naam';

  @override
  String contractRenamedSnack(String name) {
    return 'Hernoemd naar \"$name\"';
  }

  @override
  String contractAliasCleared(String name) {
    return 'Naam hersteld naar \"$name\"';
  }

  @override
  String get contractStopTitle => 'Deze sync definitief stoppen?';

  @override
  String get contractStopBody =>
      'Stopt de synchronisatie definitief op beide apparaten. Opgeslagen bestanden worden nooit gewist.';

  @override
  String get contractStopButton => 'Definitief stoppen';

  @override
  String get contractStoppedSnack => 'Sync gestopt';

  @override
  String get contractDeleteTitle => 'Deze sync verwijderen?';

  @override
  String contractDeleteBody(String name) {
    return '\"$name\" verwijderen van dit apparaat? Opgeslagen bestanden worden nooit gewist.';
  }

  @override
  String contractDeletedSnack(String name) {
    return '\"$name\" verwijderd';
  }

  @override
  String contractMissingFoundSnack(int count) {
    return '$count bestanden niet gevonden in vorige mappen';
  }

  @override
  String get contractUpdatedDefaultSnack =>
      'Standaardmap wordt gebruikt voor nieuwe bestanden';

  @override
  String get contractUpdatedDestSnack =>
      'Doelmap bijgewerkt voor nieuwe bestanden';

  @override
  String get contractUpdatedRulesSnack =>
      'Doelmap en indeling bijgewerkt voor nieuwe bestanden';

  @override
  String contractRefreshTitle(String peer) {
    return 'Ontbrekende bestanden vragen aan $peer?';
  }

  @override
  String contractRefreshBody(int count, String peer) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count opgeslagen bestanden ontbreken lokaal.',
      one: '1 opgeslagen bestand ontbreekt lokaal.',
    );
    return '$_temp0 $peer vragen ze opnieuw te sturen? Als het apparaat offline is, start dit automatisch bij herverbinding.';
  }

  @override
  String get contractRefreshButton => 'Bestanden opvragen';

  @override
  String contractRefreshSent(String peer) {
    return 'Verzoek verstuurd naar $peer';
  }

  @override
  String contractRefreshQueuedSnack(String peer) {
    return 'In wachtrij — $peer verstuurt de bestanden bij herverbinding';
  }

  @override
  String contractRefreshNoneAvail(String peer) {
    return 'Ontbrekende bestanden zijn niet meer ongewijzigd aanwezig op $peer';
  }

  @override
  String contractRefreshStarting(int available, int total, String peer) {
    return '$available van $total ontbrekende bestanden ophalen van $peer…';
  }

  @override
  String get contractTitle => 'Sync-details';

  @override
  String get contractNotFound => 'Sync niet gevonden';

  @override
  String get contractNotFoundSub => 'Deze sync bestaat niet meer.';

  @override
  String contractDefaultSuffix(String path) {
    return '$path (standaard)';
  }

  @override
  String get contractSaveChanges => 'Wijzigingen opslaan';

  @override
  String get contractMoveCancelled => 'Verplaatsen geannuleerd';

  @override
  String get contractSourceFolder => 'Bronmap';

  @override
  String get contractReceiverLayout => 'Opgeslagen mapindeling';

  @override
  String contractOrganizedPrivately(String peer) {
    return 'Privé gesorteerd door $peer';
  }

  @override
  String contractSendingTo(String peer) {
    return 'Verzenden naar $peer';
  }

  @override
  String contractReceivingFrom(String peer) {
    return 'Ontvangen van $peer';
  }

  @override
  String contractOriginalName(String name) {
    return 'Originele naam: $name';
  }

  @override
  String contractProgressSummary(String synced, int pending) {
    return '$synced gesynchroniseerd • $pending in wachtrij';
  }

  @override
  String get contractUpToDate => 'Al helemaal bijgewerkt';

  @override
  String contractInviteSent(String peer) {
    return 'Uitnodiging verzonden naar $peer';
  }

  @override
  String get contractResendInvite => 'Opnieuw sturen';

  @override
  String get contractStopSub =>
      'Stop deze sync definitief op beide apparaten. Opgeslagen kopieën blijven veilig.';

  @override
  String get contractDeleteTileTitle => 'Sync verwijderen';

  @override
  String get contractDeleteTileSub =>
      'Uit je lijst verwijderen. Opgeslagen bestanden blijven onaangetast.';

  @override
  String get contractTechDetails => 'Technische details';

  @override
  String get contractSyncId => 'Sync-ID';

  @override
  String get contractProtocol => 'Protocol';

  @override
  String get presetsTitle => 'Sorteerpresets';

  @override
  String get presetsCreatedSnack => 'Preset aangemaakt';

  @override
  String get presetsUpdatedSnack => 'Preset bijgewerkt';

  @override
  String presetsDeleteTitle(String name) {
    return '\"$name\" verwijderen?';
  }

  @override
  String get presetsDeleteBody =>
      'Verwijdert deze preset. Bestaande syncs en opgeslagen bestanden blijven ongemoeid.';

  @override
  String presetsDeletedSnack(String name) {
    return '\"$name\" verwijderd';
  }

  @override
  String get presetsRestoreTitle => 'Standaardpresets herstellen?';

  @override
  String get presetsRestoreBody =>
      'Herstelt de 4 standaardpresets. Bestaande syncs worden niet gewijzigd.';

  @override
  String get presetsRestoredSnack => 'Standaardpresets hersteld';

  @override
  String get presetsNewButton => 'Nieuwe preset';

  @override
  String get presetsEmptyTitle => 'Nog geen presets';

  @override
  String get presetsEmptySub =>
      'Maak een preset of herstel de standaarden om inkomende bestanden te sorteren.';

  @override
  String get presetsIntro =>
      'Presets sorteren inkomende bestanden in één tik en blijven privé op dit apparaat.';

  @override
  String get presetsEditTooltip => 'Preset bewerken';

  @override
  String get presetsDeleteTooltip => 'Preset verwijderen';

  @override
  String get presetEditorPhoto => 'Foto';

  @override
  String get presetEditorVideo => 'Video';

  @override
  String get presetEditorDocument => 'Document';

  @override
  String get presetEditorNoDate => 'Geen datum';

  @override
  String get presetEditorEmptyTemplate => 'Patroon mag niet leeg zijn';

  @override
  String get presetEditorFolderPathOpt => 'Mappad (optioneel)';

  @override
  String get presetEditorUsePath => 'Map gebruiken';

  @override
  String get presetEditorDiscardTitle => 'Wijzigingen verwerpen?';

  @override
  String get presetEditorDiscardBody =>
      'Je wijzigingen zijn nog niet opgeslagen.';

  @override
  String get presetEditorKeepEditing => 'Verder bewerken';

  @override
  String get presetEditorApplyReturn => 'Toepassen';

  @override
  String get presetEditorEnterName => 'Geef je preset een naam';

  @override
  String get presetEditorTitleNew => 'Nieuwe preset';

  @override
  String get presetEditorTitleEdit => 'Preset bewerken';

  @override
  String get presetEditorTitleApprove => 'Sortering aanpassen';

  @override
  String get presetEditorTitleContract => 'Map & sortering bewerken';

  @override
  String get presetEditorSavePreset => 'Preset opslaan';

  @override
  String get presetEditorApplyRules => 'Toepassen';

  @override
  String get presetEditorSaveAsTitle => 'Opslaan als preset';

  @override
  String get presetEditorSaveAsSub =>
      'Hergebruik deze indeling bij toekomstige syncs';

  @override
  String get presetEditorSectionDetails => 'Gegevens';

  @override
  String get presetEditorNameLabel => 'Naam';

  @override
  String get presetEditorNameHint => 'bijv. Fotobibliotheek thuis';

  @override
  String get presetEditorSubLabel => 'Korte omschrijving (optioneel)';

  @override
  String get presetEditorSubHint => 'bijv. Foto\'s per maand & apparaat';

  @override
  String get presetEditorIconLabel => 'Pictogram';

  @override
  String get presetEditorDefaultFolder => 'Standaard doelmap (optioneel)';

  @override
  String get presetEditorDestFolder => 'Doelmap';

  @override
  String get presetEditorSafLabel => 'Map (tik op Bladeren)';

  @override
  String get presetEditorDesktopLabel =>
      'Mappad (leeg voor automatische submap)';

  @override
  String get presetEditorSafHint => 'Tik op Bladeren om een map te kiezen';

  @override
  String get presetEditorClearFolder => 'Map wissen';

  @override
  String get presetEditorSectionPattern => 'Map- & bestandsindeling';

  @override
  String presetEditorPatternHint(String example) {
    return 'Gebruik variabelen in mappen of namen, bijv. $example.';
  }

  @override
  String get presetEditorTemplateLabel => 'Patroon';

  @override
  String get presetEditorLivePreview => 'Voorbeeld';

  @override
  String get presetEditorTimezoneLabel => 'Tijdzone';

  @override
  String get presetEditorTimezoneHint => 'UTC of Europe/Amsterdam';

  @override
  String get presetEditorFallbackLabel => 'Terugvalpatroon zonder datum';

  @override
  String get presetEditorManageTypes => 'Bestandstypen';

  @override
  String get presetEditorManageTypesSub =>
      'Kies welke extensies bij elk type horen';

  @override
  String get fileTypesTitle => 'Bestandstypen';

  @override
  String get fileTypesEnterName =>
      'Geef een naam op (bijv. Foto\'s, RAW, Docs)';

  @override
  String fileTypesSavedSnack(String name) {
    return '\"$name\" opgeslagen';
  }

  @override
  String get fileTypesReassignTitle => 'Extensie verplaatsen?';

  @override
  String fileTypesReassignBody(String message, String name) {
    return '$message.\n\nVerplaatsen naar \"$name\"?';
  }

  @override
  String get fileTypesReassignButton => 'Verplaatsen';

  @override
  String fileTypesRenameFallback(String name) {
    return '\"$name\" hernoemen';
  }

  @override
  String fileTypesEditTitle(String name) {
    return '\"$name\" bewerken';
  }

  @override
  String get fileTypesAddTitle => 'Bestandstype toevoegen';

  @override
  String get fileTypesCategoryLabel => 'Categorienaam';

  @override
  String get fileTypesCategoryHint => 'bijv. Foto\'s, Video\'s, RAW, Docs';

  @override
  String get fileTypesExtLabel => 'Bestandsextensies';

  @override
  String get fileTypesExtHint => 'bijv. cr3, dng, nef, arw';

  @override
  String get fileTypesMediaLabel => 'Mediatypen (optioneel)';

  @override
  String get fileTypesMediaHint => 'bijv. image/x-canon-cr3, image/*';

  @override
  String get fileTypesFallbackHelper =>
      'Voor bestanden die bij geen ander type passen. Je kunt de mapnaam aanpassen (bijv. OTHER → Overig).';

  @override
  String fileTypesDeleteTitle(String name) {
    return '\"$name\" verwijderen?';
  }

  @override
  String get fileTypesDeleteBody =>
      'Toekomstige bestanden van dit type gaan naar OTHER. Reeds opgeslagen bestanden blijven staan.';

  @override
  String fileTypesDeletedSnack(String name) {
    return '\"$name\" verwijderd';
  }

  @override
  String get fileTypesRestoreTitle => 'Standaard bestandstypen herstellen?';

  @override
  String get fileTypesRestoreBody =>
      'Herstelt standaardtypen en verwijdert eigen typen. Opgeslagen bestanden blijven ongemoeid.';

  @override
  String get fileTypesRestoredSnack => 'Standaard bestandstypen hersteld';

  @override
  String get fileTypesAddButton => 'Toevoegen';

  @override
  String get fileTypesIntro =>
      'Groepeer extensies in mapcategorieën. Geldt alleen voor nieuw ontvangen bestanden.';

  @override
  String get fileTypesFallbackBadge => 'Alle overige bestanden';

  @override
  String fileTypesEditTooltip(String name) {
    return '$name bewerken';
  }

  @override
  String fileTypesRenameTooltip(String name) {
    return '$name hernoemen';
  }

  @override
  String fileTypesDeleteTooltip(String name) {
    return '$name verwijderen';
  }

  @override
  String get logsTitle => 'Diagnoselogs';

  @override
  String logsSavedSnack(String path) {
    return 'Logs opgeslagen in $path';
  }

  @override
  String get logsExportCancelled => 'Export geannuleerd';

  @override
  String logsExportError(String error) {
    return 'Kan logs niet exporteren: $error';
  }

  @override
  String get logsCopiedSnack => 'Logs gekopieerd';

  @override
  String get logsDownloadButton => 'Exporteren';

  @override
  String get logsCopyTooltip => 'Logs kopiëren';

  @override
  String get logsClearTooltip => 'Weergave wissen';

  @override
  String get logsFilterAll => 'Alle';

  @override
  String get logsFilterInfo => 'Info';

  @override
  String get logsFilterWarnError => 'Waarschuwing / Fout';

  @override
  String get logsFollow => 'Volgen';

  @override
  String get logsSearchHint => 'Zoek in logs (bijv. sync, fout)…';

  @override
  String get logsEmptyTitle => 'Geen overeenkomende logs';

  @override
  String get logsEmptySub =>
      'Activiteit, overdrachten en fouten verschijnen hier.';

  @override
  String get settingsTitle => 'Instellingen';

  @override
  String get settingsSectionDevice => 'Dit apparaat';

  @override
  String get settingsDeviceName => 'Apparaatnaam';

  @override
  String get settingsDeviceNameLabel => 'Naam die andere apparaten zien';

  @override
  String get settingsDeviceNameUpdated => 'Apparaatnaam bijgewerkt';

  @override
  String get settingsNetworkAddress => 'Netwerkadres';

  @override
  String get settingsAddressCopied => 'Adres gekopieerd';

  @override
  String get settingsDeviceId => 'Apparaat-ID';

  @override
  String get settingsDeviceIdCopied => 'Apparaat-ID gekopieerd';

  @override
  String get settingsListeningPort => 'Luisterpoort';

  @override
  String get settingsPortDialogBody =>
      'Laat leeg voor automatisch, of stel een vaste poort in (bijv. 49210).';

  @override
  String get settingsPortFieldLabel => 'Poort (optioneel)';

  @override
  String get settingsPortHint => 'Automatisch';

  @override
  String get settingsPortInvalid => 'Kies een poort tussen 1024 en 65535';

  @override
  String get settingsPortAutoSnack => 'Overgeschakeld op automatische poort';

  @override
  String settingsPortFixedSnack(int port) {
    return 'Luistert op poort $port';
  }

  @override
  String settingsPortFixed(int port) {
    return 'Vast ($port)';
  }

  @override
  String get settingsPortDefault => 'Standaard (49210)';

  @override
  String get settingsWifiDiscovery => 'Wi-Fi-detectie';

  @override
  String get settingsWifiDiscoverySub =>
      'Vindt automatisch apparaten in de buurt op Wi-Fi';

  @override
  String get settingsSectionSync => 'Synchronisatie';

  @override
  String get settingsAutoSync => 'Auto-sync op Wi-Fi';

  @override
  String get settingsAutoSyncSub =>
      'Synchroniseer automatisch op hetzelfde netwerk';

  @override
  String get settingsBackgroundPerm => 'Achtergrondtoestemming';

  @override
  String get settingsBackgroundAllowed =>
      'Toegestaan — synchroniseert op de achtergrond';

  @override
  String get settingsBackgroundRestricted =>
      'Beperkt door batterijbesparing — tik om toe te staan';

  @override
  String get settingsResetDirectTitle => 'Direct Link-gegevens resetten';

  @override
  String get settingsResetDirectDialogTitle => 'Direct Link-gegevens resetten?';

  @override
  String get settingsResetDirectBody =>
      'Maakt een nieuwe Direct Link QR voor deze telefoon. Andere telefoons moeten deze eenmalig scannen.';

  @override
  String get settingsResetDirectSub =>
      'Genereer een nieuwe Direct Link QR voor deze telefoon';

  @override
  String get settingsResetDirectButton => 'Resetten';

  @override
  String get settingsResetDirectSnack =>
      'Direct Link-gegevens gereset. Deel je nieuwe QR bij de volgende verbinding.';

  @override
  String get settingsSectionStorage => 'Opslag & indeling';

  @override
  String get settingsDefaultFolder => 'Standaard doelmap';

  @override
  String get settingsDefaultFolderUpdated =>
      'Standaard doelmap bijgewerkt voor nieuwe syncs.';

  @override
  String get settingsDefaultFolderNotAvailable => 'Niet beschikbaar';

  @override
  String get settingsDefaultFolderNotSet =>
      'Niet ingesteld — kies een map op dit apparaat voor nieuwe inkomende syncs.';

  @override
  String settingsDefaultFolderConfigured(String path, String freePart) {
    return '$path$freePart\nGebruikt voor nieuwe inkomende syncs.';
  }

  @override
  String settingsFreeSpace(String size) {
    return ' • $size vrij';
  }

  @override
  String get settingsAppPrivateOpenError =>
      'Deze map staat in app-interne opslag. Kies een gedeelde map.';

  @override
  String get settingsPresetsSubEmpty => 'Sorteerpresets beheren';

  @override
  String settingsPresetsSubCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count opgeslagen presets',
      one: '1 opgeslagen preset',
    );
    return '$_temp0';
  }

  @override
  String get settingsFileTypesSubEmpty => 'Bestandstype-mappen aanpassen';

  @override
  String get settingsSectionBackup => 'Back-up & herstel';

  @override
  String get settingsExportBackup => 'Back-up exporteren';

  @override
  String get settingsExportBackupSub =>
      'Sla gekoppelde apparaten en syncs op in een bestand';

  @override
  String get settingsExportDialogBody =>
      'Slaat de identiteit, gekoppelde apparaten en syncs van dit apparaat op in een back-upbestand.';

  @override
  String get settingsExportIncludeHistory => 'Geschiedenis meenemen';

  @override
  String get settingsExportIncludeHistorySub =>
      'Voeg eerdere bestanden en activiteit toe (groter bestand)';

  @override
  String get settingsExportPassphraseLabel => 'Wachtwoord (verplicht)';

  @override
  String get settingsExportPassphraseHint =>
      'Minimaal 8 tekens om je apparaatsleutel te versleutelen';

  @override
  String get settingsExportButton => 'Exporteren';

  @override
  String settingsExportedPathSnack(String path, String devices, String syncs) {
    return 'Back-up opgeslagen in $path ($devices, $syncs)';
  }

  @override
  String settingsExportedSnack(String devices, String syncs) {
    return 'Back-up geëxporteerd ($devices, $syncs)';
  }

  @override
  String get settingsImportBackup => 'Back-up importeren';

  @override
  String get settingsImportBackupSub =>
      'Herstel gekoppelde apparaten en syncs uit een bestand';

  @override
  String get settingsImportInvalid =>
      'Het gekozen bestand is geen geldige ORCSync-back-up.';

  @override
  String settingsImportReadError(String error) {
    return 'Kon back-upbestand niet lezen: $error';
  }

  @override
  String get settingsImportDialogTitle => 'Herstellen uit back-up?';

  @override
  String settingsImportFromDevice(String device) {
    return 'Back-up van \"$device\"';
  }

  @override
  String settingsImportCounts(int peers, int syncs) {
    String _temp0 = intl.Intl.pluralLogic(
      peers,
      locale: localeName,
      other: '$peers gekoppelde apparaten',
      one: '1 gekoppeld apparaat',
    );
    String _temp1 = intl.Intl.pluralLogic(
      syncs,
      locale: localeName,
      other: '$syncs syncs',
      one: '1 sync',
    );
    return '$_temp0, $_temp1';
  }

  @override
  String get settingsImportWithHistory => ' (met geschiedenis)';

  @override
  String get settingsImportWithoutHistory => ' (zonder geschiedenis)';

  @override
  String get settingsImportDialogBody =>
      'Vervangt de gekoppelde apparaten en syncs op dit apparaat. Opgeslagen bestanden worden nooit gewist.';

  @override
  String get settingsImportPassphraseLabel => 'Back-upwachtwoord';

  @override
  String get settingsImportButton => 'Herstellen';

  @override
  String settingsRestoredSnack(String devices, String syncs) {
    return '$devices en $syncs hersteld';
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
  String get settingsSectionAppearance => 'Weergave';

  @override
  String get settingsTheme => 'Thema';

  @override
  String get settingsThemeDark => 'Donker';

  @override
  String get settingsThemeLight => 'Licht';

  @override
  String get settingsThemeSystem => 'Systeem';

  @override
  String get settingsLanguage => 'Taal';

  @override
  String get settingsLanguageAuto => 'Auto';

  @override
  String get settingsLanguageFollowSystem => 'Volg apparaattaal';

  @override
  String get settingsSectionDiagnostics => 'Diagnostiek';

  @override
  String get settingsDiagnosticLogsSub =>
      'Bekijk, kopieer of exporteer app-logs';

  @override
  String get settingsQuitApp => 'ORCSync volledig afsluiten';

  @override
  String get settingsQuitAppSub => 'Stop achtergrond-sync en sluit de app';

  @override
  String get settingsSectionAbout => 'Over ORCSync';

  @override
  String settingsAboutVersion(String appVersion, String coreVersion) {
    return 'ORCSync $appVersion • Core $coreVersion';
  }

  @override
  String get settingsAboutNote =>
      'Verwijderen bij de afzender wist nooit kopieën die al zijn opgeslagen bij de ontvanger.';

  @override
  String get settingsAboutPrivacyPolicy => 'Privacybeleid';

  @override
  String get settingsAboutPrivacyPolicySub => 'orcsoftware.org/orcsync/privacy';

  @override
  String get settingsAboutWebsite => 'Website & ondersteuning';

  @override
  String get settingsAboutWebsiteSub => 'orcsoftware.org/orcsync';

  @override
  String get settingsAboutLicenses => 'Open-sourcelicenties';

  @override
  String get settingsAboutLicensesSub => 'Licenties van software van derden';

  @override
  String settingsAboutLinkCopied(String url) {
    return 'Link gekopieerd: $url';
  }

  @override
  String get suggestionPhotosVideos => 'Foto\'s & video\'s';

  @override
  String get suggestionDocuments => 'Documenten';

  @override
  String get suggestionTypeYearMonth => 'Bestandstype / Jaar-Maand';

  @override
  String get suggestionYearMonth => 'Jaar / Maand';

  @override
  String get suggestionDateFilename => 'Datum in bestandsnaam';

  @override
  String get suggestionTypeUnsorted => 'Bestandstype / Ongesorteerd';

  @override
  String get suggestionUnsortedFolders => 'Ongesorteerd / Originele mappen';
}
