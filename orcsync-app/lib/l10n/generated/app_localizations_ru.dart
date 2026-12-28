// ignore_for_file: deprecated_member_use

// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Russian (`ru`).
class AppLocalizationsRu extends AppLocalizations {
  AppLocalizationsRu([String locale = 'ru']) : super(locale);

  @override
  String get appTitle => 'ORCSync';

  @override
  String get commonCancel => 'Отмена';

  @override
  String get commonSave => 'Сохранить';

  @override
  String get commonApply => 'Применить';

  @override
  String get commonDelete => 'Удалить';

  @override
  String get commonRemove => 'Убрать';

  @override
  String get commonDiscard => 'Сбросить';

  @override
  String get commonRetry => 'Повторить';

  @override
  String get commonRefresh => 'Обновить';

  @override
  String get commonDismiss => 'Скрыть';

  @override
  String get commonDetails => 'Подробнее';

  @override
  String get commonReview => 'Проверить';

  @override
  String get commonDecline => 'Отклонить';

  @override
  String get commonTrust => 'Доверять';

  @override
  String get commonPair => 'Связать';

  @override
  String get commonAdd => 'Добавить';

  @override
  String get commonChoose => 'Выбрать';

  @override
  String get commonChange => 'Изменить';

  @override
  String get commonBrowse => 'Обзор';

  @override
  String get commonPaste => 'Вставить';

  @override
  String get commonEdit => 'Изменить';

  @override
  String get commonRename => 'Переименовать';

  @override
  String get commonReset => 'Сбросить';

  @override
  String get commonEnd => 'Завершить';

  @override
  String get commonAllow => 'Разрешить';

  @override
  String get commonNotNow => 'Не сейчас';

  @override
  String get commonOpenFolder => 'Открыть папку';

  @override
  String get commonOpenFolderTooltip => 'Открыть папку';

  @override
  String get commonSyncNow => 'Синхронизировать';

  @override
  String get commonSyncing => 'Синхронизация…';

  @override
  String get commonPause => 'Пауза';

  @override
  String get commonResume => 'Продолжить';

  @override
  String get commonScan => 'Поиск';

  @override
  String get commonScanning => 'Поиск…';

  @override
  String get commonLoading => 'Загрузка…';

  @override
  String get commonHide => 'Скрыть';

  @override
  String get commonFull => 'Полный';

  @override
  String get commonUnlimited => 'Без лимита';

  @override
  String get commonCustomEllipsis => 'Свой…';

  @override
  String get commonAllFiles => 'Все файлы';

  @override
  String get commonOneTime => 'Разовая';

  @override
  String get commonReceiving => 'Получение';

  @override
  String get commonSending => 'Отправка';

  @override
  String get commonReceived => 'Получено';

  @override
  String get commonSent => 'Отправлено';

  @override
  String get commonIncoming => 'Входящие';

  @override
  String get commonOutgoing => 'Исходящие';

  @override
  String get commonSystem => 'Система';

  @override
  String get commonThisDevice => 'Это устройство';

  @override
  String get commonOtherDevice => 'другое устройство';

  @override
  String get commonUnnamedDevice => 'Устройство без имени';

  @override
  String get commonOrcsyncDevice => 'Устройство ORCSync';

  @override
  String get commonFolder => 'Папка';

  @override
  String get commonLocalFolder => 'Локальная папка';

  @override
  String get commonAndroidFolder => 'Папка Android';

  @override
  String get commonDefaultFolder => 'Папка по умолчанию';

  @override
  String get commonSavedFolder => 'Папка сохранения';

  @override
  String get commonSavedSync => 'Сохранённая синхронизация';

  @override
  String get commonSync => 'Синхронизация';

  @override
  String get commonLogs => 'Журнал';

  @override
  String get commonViewLogs => 'Открыть журнал';

  @override
  String get commonSettings => 'Настройки';

  @override
  String get commonDirectLink => 'Direct Link';

  @override
  String get commonRestoreDefaults => 'Сбросить';

  @override
  String get commonMoreOptions => 'Дополнительно';

  @override
  String commonCouldNotOpenFolder(String path) {
    return 'Не удалось открыть папку ($path)';
  }

  @override
  String commonCouldNotOpenNamedFolder(String name, String path) {
    return 'Не удалось открыть «$name» ($path)';
  }

  @override
  String commonFileCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count файлов',
      many: '$count файлов',
      few: '$count файла',
      one: '1 файл',
    );
    return '$_temp0';
  }

  @override
  String commonDeviceCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count устройств',
      many: '$count устройств',
      few: '$count устройства',
      one: '1 устройство',
    );
    return '$_temp0';
  }

  @override
  String commonSyncRuleCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count синхронизаций',
      many: '$count синхронизаций',
      few: '$count синхронизации',
      one: '1 синхронизация',
    );
    return '$_temp0';
  }

  @override
  String get statusOnline => 'В сети';

  @override
  String get statusOffline => 'Не в сети';

  @override
  String get statusChecking => 'Проверка…';

  @override
  String get statusRevoked => 'Отозвано';

  @override
  String get statusWifi => 'Wi-Fi';

  @override
  String get statusActive => 'Активна';

  @override
  String get statusExpired => 'Истекло';

  @override
  String get statusPendingApproval => 'Ожидает ответа';

  @override
  String get statusPaused => 'На паузе';

  @override
  String get statusDeclined => 'Отклонено';

  @override
  String get statusStopped => 'Остановлена';

  @override
  String get statusCompleted => 'Завершена';

  @override
  String get statusUnknown => 'Неизвестно';

  @override
  String get statusInSync => 'Синхронизировано';

  @override
  String get statusCheckingFiles => 'Проверка файлов';

  @override
  String get statusOutOfSync => 'Нужен перенос';

  @override
  String get statusMovingFiles => 'Перенос файлов';

  @override
  String get statusFilesMissing => 'Нет файлов';

  @override
  String get statusMoveCancelled => 'Перенос отменён';

  @override
  String get statusMoveFailed => 'Ошибка переноса';

  @override
  String get timeNeverSynced => 'Ещё не синхронизировано';

  @override
  String get timeJustNow => 'Только что';

  @override
  String timeMinutesAgo(int count) {
    return '$count мин назад';
  }

  @override
  String timeHoursAgo(int count) {
    return '$count ч назад';
  }

  @override
  String timeDaysAgo(int count) {
    return '$count дн назад';
  }

  @override
  String get timeEarlier => 'Ранее';

  @override
  String get timeToday => 'Сегодня';

  @override
  String get timeYesterday => 'Вчера';

  @override
  String get homeTabDevices => 'Устройства';

  @override
  String get homeTabFeed => 'Лента';

  @override
  String get homeTabFolders => 'Папки';

  @override
  String get homeTitleDevices => 'Устройства';

  @override
  String get homeTitleSync => 'ORCSync';

  @override
  String get homeTitleFolders => 'Папки';

  @override
  String get homeStarting => 'Запуск ORCSync…';

  @override
  String get homePairDevice => 'Связать';

  @override
  String get homeNewSync => 'Отправить';

  @override
  String homeDirectLinkBanner(String detail) {
    return 'Direct Link активен • $detail';
  }

  @override
  String get homeStartupFolderTitle => 'Папка для сохранения';

  @override
  String get homeStartupFolderBody =>
      'Выберите папку для входящих файлов (например, Download/ORCSync), чтобы принимать передачи сразу.';

  @override
  String get homeStartupFolderGrant => 'Выбрать папку';

  @override
  String homeStartupFolderSaved(String path) {
    return 'Папка по умолчанию: $path';
  }

  @override
  String errorPeerUnavailableTitle(String peer) {
    return 'Нет связи с $peer';
  }

  @override
  String get errorPeerUnavailableDetail =>
      'Проверьте, что оба устройства подключены к одной сети Wi-Fi.';

  @override
  String get errorRemotePermissionTitle => 'Нет доступа к папке получателя';

  @override
  String errorRemotePermissionDetail(String peer, String message) {
    return 'ORCSync на «$peer» не смог записать в папку назначения ($message).';
  }

  @override
  String get errorFolderAccessTitle => 'Нужен доступ к папке';

  @override
  String errorFolderAccessDetail(String folder) {
    return 'У ORCSync больше нет прав на чтение «$folder».';
  }

  @override
  String get errorRegrantAccess => 'Выдать доступ';

  @override
  String get errorRemoteUnavailableTitle => 'Папка назначения недоступна';

  @override
  String errorRemoteUnavailableDetail(String peer) {
    return 'Папка назначения на «$peer» сейчас недоступна.';
  }

  @override
  String get errorFolderUnavailableTitle => 'Папка недоступна';

  @override
  String errorFolderUnavailableDetail(String folder) {
    return 'Папка «$folder» сейчас недоступна.';
  }

  @override
  String get errorStorageFullTitle => 'Недостаточно места';

  @override
  String get errorStorageFullDetail =>
      'Освободите место на диске, чтобы продолжить синхронизацию.';

  @override
  String get errorCheckStorage => 'Проверить память';

  @override
  String get errorOutOfDateTitle => 'Правило устарело';

  @override
  String errorOutOfDateDetail(String peer) {
    return 'Эта синхронизация больше не совпадает с настройками «$peer».';
  }

  @override
  String get errorIntegrityTitle => 'Ошибка проверки';

  @override
  String get errorIntegrityDetail =>
      'Файл не прошёл проверку целостности и не был сохранён.';

  @override
  String get errorUnsupportedTitle => 'Параметр не поддерживается';

  @override
  String errorUnsupportedDetail(String peer) {
    return '«$peer» не поддерживает один из параметров этой синхронизации.';
  }

  @override
  String get errorAdjustOptions => 'Изменить параметры';

  @override
  String get errorRevokedTitle => 'Синхронизация остановлена';

  @override
  String errorRevokedDetail(String peer) {
    return 'Эта синхронизация была остановлена на «$peer».';
  }

  @override
  String get errorValidationTitle => 'Некорректные данные';

  @override
  String get errorGenericTitle => 'Что-то пошло не так';

  @override
  String get errorActionFailedTitle => 'Не удалось выполнить';

  @override
  String get errorDeviceUnreachable => 'Устройство недоступно';

  @override
  String get securityCodeLabel => 'Код безопасности';

  @override
  String get securityCodeTapFull => 'Нажмите, чтобы показать полный код';

  @override
  String get securityCodeCopyFull => 'Скопировать полный код';

  @override
  String get securityCodeCopied => 'Код безопасности скопирован';

  @override
  String get sizeLimitCustomTitle => 'Свой лимит размера файла';

  @override
  String sizeLimitInputLabel(String unit) {
    return 'Размер ($unit)';
  }

  @override
  String get sizeLimitHintGb => 'например, 25';

  @override
  String get sizeLimitHintMb => 'например, 750';

  @override
  String sizeLimitCustomSelected(String size) {
    return 'Свой ($size)';
  }

  @override
  String get sizeLimitNoLimit => 'Без лимита';

  @override
  String sizeLimitMax(String size) {
    return 'До $size';
  }

  @override
  String get collisionSectionTitle => 'Обновление файлов с тем же именем';

  @override
  String get collisionSectionSubtitle =>
      'Как сохранять обновлённые файлы на этом устройстве.';

  @override
  String get collisionReplaceTitle => 'Заменять существующий файл';

  @override
  String get collisionReplaceSubtitle =>
      'По умолчанию • Обновляет полученную копию. Изменённые вами файлы не трогаются.';

  @override
  String get collisionRenameTitle => 'Оставлять новый, старый — с датой';

  @override
  String get collisionRenameSubtitle =>
      'Новый файл сохраняет имя, а к предыдущей копии добавляется дата.';

  @override
  String get collisionAddTitle => 'Сохранять оба (дата у нового)';

  @override
  String get collisionAddSubtitle =>
      'Существующий файл остаётся на месте, к новой копии добавляется дата.';

  @override
  String collisionPreviewAdd(String filename, String stamped) {
    return 'Был: $filename  •  Новый: $stamped';
  }

  @override
  String collisionPreviewRename(String filename, String stamped) {
    return 'Новый: $filename  •  Предыдущий: $stamped';
  }

  @override
  String collisionPreviewReplace(String filename) {
    return 'Новая версия заменяет копию: $filename';
  }

  @override
  String get cycleLoopBlockedTitle => 'Зацикливание предотвращено';

  @override
  String cycleLoopSendingBody(String syncLabel, String peer) {
    return 'Эта папка уже получает «$syncLabel» от $peer. Отправка обратно вызовет цикл — выберите другую папку.';
  }

  @override
  String cycleLoopReceivingBody(String syncLabel, String peer) {
    return 'Эта папка уже отправляет «$syncLabel» на $peer. Сохранение сюда вызовет цикл — выберите другую папку.';
  }

  @override
  String get cycleRelayTitle => 'Передача на другое устройство';

  @override
  String cycleRelayBody(String syncLabel, String peer) {
    return 'Эта папка уже получает «$syncLabel» от $peer. Делиться ею с другим устройством безопасно — ORCSync сам предотвращает циклы.';
  }

  @override
  String get cycleAnotherSync => 'другая синхронизация';

  @override
  String get cycleAnotherDevice => 'другое устройство';

  @override
  String get presetKeepFoldersName => 'Как в источнике';

  @override
  String get presetKeepFoldersSub => 'Исходные папки';

  @override
  String get presetByDateName => 'По дате';

  @override
  String get presetByDateSub => 'Год / Месяц';

  @override
  String get presetTypeDateName => 'Тип и дата';

  @override
  String get presetTypeDateSub => 'PHOTO / 2026-11';

  @override
  String get presetSenderDateName => 'Отправитель и дата';

  @override
  String get presetSenderDateSub => 'Устройство / Месяц';

  @override
  String get incomingSaveDestination => 'Куда сохранять';

  @override
  String get incomingChooseFolder => 'Выбрать папку';

  @override
  String get incomingAndroidPickHint =>
      'Выберите папку на устройстве (например, Download/ORCSync), чтобы файлы были видны в обычном файловом менеджере.';

  @override
  String get incomingAppPrivateNotice =>
      'Сохранено во внутренней папке приложения (скрыто от файловых менеджеров).';

  @override
  String get incomingMoveToShared => 'Перенести в общую папку';

  @override
  String get incomingSetDefault =>
      'Использовать по умолчанию для новых синхронизаций';

  @override
  String get incomingSelectFolderHint => 'Выберите папку…';

  @override
  String get incomingOtherFolder => 'Другая папка…';

  @override
  String get incomingOrganizeFiles => 'Сортировка файлов';

  @override
  String get incomingCustomLayout => 'Своя схема';

  @override
  String get incomingCustomize => 'Настроить…';

  @override
  String get incomingCustomActiveHint =>
      'Используется своя схема. Нажмите на пресет ниже, чтобы переключиться.';

  @override
  String get incomingTemplateIssue => 'Ошибка в шаблоне';

  @override
  String get incomingExampleFile => 'Пример пути файла';

  @override
  String get incomingPrivacyNote =>
      'Папка сохранения и схема сортировки остаются приватными на этом устройстве.';

  @override
  String get incomingUnlimitedSize => 'Без лимита размера';

  @override
  String get incomingSharingPreview => 'Схема видна отправителю';

  @override
  String get incomingLayoutPrivate => 'Схема приватна';

  @override
  String get incomingMaxAcceptedSize => 'Макс. размер файла';

  @override
  String get incomingSharePreviewTitle => 'Показывать схему папок отправителю';

  @override
  String get incomingSharePreviewSubtitle => 'Выключено по умолчанию.';

  @override
  String get transferSending => 'Отправка';

  @override
  String get transferReceiving => 'Получение';

  @override
  String transferHeader(
    String direction,
    int current,
    int total,
    String bytes,
  ) {
    return '$direction • $current из $total • $bytes';
  }

  @override
  String transferVerifyingFile(String fileName) {
    return 'Проверка $fileName…';
  }

  @override
  String transferLiveCounterReceiving(int done, int total) {
    return 'Получение $done из $total';
  }

  @override
  String transferLiveCounterSending(int done, int total) {
    return 'Отправка $done из $total';
  }

  @override
  String get transferReceivingEllipsis => 'Получение файлов…';

  @override
  String get transferSendingEllipsis => 'Отправка файлов…';

  @override
  String get transferringEllipsis => 'Передача…';

  @override
  String migrationMovingBanner(
    String name,
    int moved,
    int total,
    String missingPart,
  ) {
    return 'Перенос «$name» • $moved из $total$missingPart';
  }

  @override
  String migrationMissingSuffix(int count) {
    return ' • $count не найдено';
  }

  @override
  String migrationCheckingBanner(String name) {
    return 'Проверка файлов для «$name»…';
  }

  @override
  String migrationPartialMissingBanner(String name, int moved, int missing) {
    return 'Не все файлы найдены для «$name» — перенесено $moved, не найдено $missing';
  }

  @override
  String migrationFailedBanner(String name) {
    return 'Не удалось завершить перенос файлов для «$name»';
  }

  @override
  String migrationOutOfSyncBanner(String name) {
    return 'Папка изменена для «$name» — файлы нужно перенести';
  }

  @override
  String get migrationReorganize => 'Перенести';

  @override
  String get migrationCardTitle => 'Сохранённые файлы';

  @override
  String migrationMovingProgress(int moved, int total) {
    return 'Перенос файлов • $moved из $total';
  }

  @override
  String get migrationChecking => 'Проверка сохранённых файлов…';

  @override
  String migrationMovingFile(String fileName) {
    return 'Перенос $fileName…';
  }

  @override
  String migrationAllInPlace(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Все $count файлов на месте.',
      many: 'Все $count файлов на месте.',
      few: 'Все $count файла на месте.',
      one: '1 сохранённый файл на месте.',
    );
    return '$_temp0';
  }

  @override
  String migrationMissingSummary(int moved, int missing) {
    return 'Перенесено $moved, не найдено на устройстве: $missing.';
  }

  @override
  String migrationMetricInPlace(int count) {
    return 'На месте: $count';
  }

  @override
  String migrationMetricMoved(int count) {
    return 'Перенесено: $count';
  }

  @override
  String migrationMetricRenamed(int count) {
    return 'Переименовано во избежание замены: $count';
  }

  @override
  String migrationMetricMissing(int count) {
    return 'Не найдено: $count';
  }

  @override
  String migrationMetricSkipped(int count) {
    return 'Пропущено (нет даты): $count';
  }

  @override
  String migrationConflictNote(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count файлов переименовано с уникальным суффиксом.',
      many:
          '$count файлов переименовано с уникальным суффиксом, чтобы не затереть существующие.',
      few:
          '$count файла переименованы с уникальным суффиксом, чтобы не затереть существующие.',
      one: '1 файл переименован с уникальным суффиксом, чтобы не затереть существующий.',
    );
    return '$_temp0';
  }

  @override
  String get migrationIdleHint =>
      'Проверьте, соответствуют ли сохранённые файлы текущей папке и схеме.';

  @override
  String get migrationCancelMove => 'Отменить перенос';

  @override
  String get migrationCheckReorganize => 'Проверить и перенести';

  @override
  String migrationRefreshingFrom(String peer) {
    return 'Запрос у $peer…';
  }

  @override
  String migrationRequestRefreshFrom(String peer) {
    return 'Запросить у $peer';
  }

  @override
  String get migrationAcknowledgeDismiss => 'Понятно, скрыть';

  @override
  String get migrationRefreshUnavailable =>
      'Повторная загрузка недоступна для режима «Только новые файлы».';

  @override
  String migrationRefreshQueued(String peer, int count) {
    return 'В очереди для $peer ($count файлов) — начнётся при подключении.';
  }

  @override
  String migrationRefreshInProgress(String peer, int restored, int total) {
    return 'Восстановление от $peer • $restored из $total…';
  }

  @override
  String migrationRefreshDone(int count, String peer) {
    return 'Восстановлены все $count файлов от $peer.';
  }

  @override
  String migrationRefreshPartial(
    int restored,
    int total,
    int unavailable,
    String peer,
  ) {
    return 'Восстановлено $restored из $total • $unavailable изменены или удалены на $peer.';
  }

  @override
  String get migrationRefreshCancelled => 'Восстановление отменено.';

  @override
  String get migrationRefreshFailed => 'Не удалось восстановить файлы.';

  @override
  String get feedPillOneTime => 'Разовая передача';

  @override
  String get feedPillShareRequest => 'Запрос обмена';

  @override
  String get feedPillMissingFiles => 'Нет файлов';

  @override
  String get feedPillReceiveError => 'Ошибка приёма';

  @override
  String get feedPillSendError => 'Ошибка отправки';

  @override
  String get feedReviewAccept => 'Проверить и принять';

  @override
  String get feedRetryNow => 'Повторить';

  @override
  String get feedAcknowledge => 'Понятно';

  @override
  String get feedRefreshFromSender => 'Запросить снова';

  @override
  String feedMoreFiles(String files, int extra) {
    return '$files и ещё $extra';
  }

  @override
  String get iconLabelFolders => 'Папки';

  @override
  String get iconLabelCalendar => 'Календарь';

  @override
  String get iconLabelMedia => 'Медиа';

  @override
  String get iconLabelPeople => 'Люди';

  @override
  String get iconLabelCamera => 'Камера';

  @override
  String get iconLabelVideo => 'Видео';

  @override
  String get iconLabelAudio => 'Аудио';

  @override
  String get iconLabelDocuments => 'Документы';

  @override
  String get iconLabelStorage => 'Диск';

  @override
  String get iconLabelFavorite => 'Избранное';

  @override
  String get iconLabelHome => 'Дом';

  @override
  String get iconLabelWork => 'Работа';

  @override
  String get iconLabelFamily => 'Семья';

  @override
  String get iconLabelDrive => 'Накопитель';

  @override
  String get tokenTipCategory => 'Тип файла';

  @override
  String get tokenTipYear => 'Год';

  @override
  String get tokenTipMonth => 'Месяц';

  @override
  String get tokenTipDay => 'День';

  @override
  String get tokenTipYearMonth => 'Год-Месяц';

  @override
  String get tokenTipRelDir => 'Исходная папка';

  @override
  String get tokenTipFilename => 'Имя файла';

  @override
  String get tokenTipStem => 'Имя без расширения';

  @override
  String get tokenTipExt => 'Расширение';

  @override
  String get tokenTipPeerName => 'Отправитель';

  @override
  String get tokenTipPeerId => 'ID отправителя';

  @override
  String get tokenTipSyncName => 'Название синхронизации';

  @override
  String get tokenTipSyncId => 'ID синхронизации';

  @override
  String get tokenTipDigest => 'Короткий ID';

  @override
  String devicesConnectedDirectly(String peer) {
    return 'Прямое подключение к $peer';
  }

  @override
  String devicesDeleteAllTitle(String peer) {
    return 'Удалить $peer и все синхронизации?';
  }

  @override
  String devicesRemoveTitle(String peer) {
    return 'Удалить $peer?';
  }

  @override
  String devicesDeleteAllBody(String peer, int incoming, int sending) {
    return 'Удалить $peer и связанные синхронизации (входящих: $incoming, исходящих: $sending)?\n\nСохранённые файлы не удаляются — устройство можно связать снова позже.';
  }

  @override
  String get devicesRemoveRevokedBody =>
      'Убрать это устройство из списка? Сохранённые файлы не удаляются — его можно связать снова позже.';

  @override
  String get devicesDeleteAllConfirm => 'Удалить устройство и синхр.';

  @override
  String get devicesRemoveConfirm => 'Удалить устройство';

  @override
  String devicesDeletedSnack(String peer) {
    return 'Удалено устройство $peer и его синхронизации';
  }

  @override
  String devicesRemovedSnack(String peer) {
    return 'Удалено: $peer';
  }

  @override
  String get devicesNoneNearby => 'Устройства ORCSync в этой сети не найдены';

  @override
  String devicesFoundNearby(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Найдено $count устройств — проверка связи…',
      many: 'Найдено $count устройств — проверка связи…',
      few: 'Найдено $count устройства — проверка связи…',
      one: 'Найдено 1 устройство — проверка связи…',
    );
    return '$_temp0';
  }

  @override
  String get devicesAppPrivateSnack =>
      'Файлы во внутренней папке приложения. Откройте синхронизацию, чтобы перенести их в общую папку.';

  @override
  String devicesSyncUpToDate(String name) {
    return '«$name» актуальна';
  }

  @override
  String devicesSyncedFiles(int count, String name) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Передано $count файлов для «$name»',
      many: 'Передано $count файлов для «$name»',
      few: 'Передано $count файла для «$name»',
      one: 'Передан 1 файл для «$name»',
    );
    return '$_temp0';
  }

  @override
  String get devicesTrustRemoved => 'Доверие отозвано';

  @override
  String get devicesNoSyncRulesYet => 'Синхронизаций пока нет';

  @override
  String devicesReceivingCount(int count) {
    return 'получение: $count';
  }

  @override
  String devicesSendingCount(int count) {
    return 'отправка: $count';
  }

  @override
  String get devicesEmptyTitle => 'Связанных устройств пока нет';

  @override
  String get devicesEmptySubtitle =>
      'Свяжите телефон или компьютер в своей сети, чтобы обмениваться папками.';

  @override
  String get devicesFindOnNetwork => 'Найти в сети';

  @override
  String devicesWantsToPair(String peer) {
    return '$peer хочет подключиться';
  }

  @override
  String devicesPairCode(String code) {
    return 'Код: $code';
  }

  @override
  String get devicesSectionTrusted => 'ДОВЕРЕННЫЕ УСТРОЙСТВА';

  @override
  String get devicesSectionNearby => 'РЯДОМ В СЕТИ';

  @override
  String get devicesConnectDirect => 'Подключить напрямую';

  @override
  String get devicesTrustRevokedNoRules =>
      'Доверие отозвано — синхронизация остановлена.';

  @override
  String devicesNoActiveRulesWith(String peer) {
    return 'Активных синхронизаций с $peer пока нет.';
  }

  @override
  String get devicesDeviceInfo => 'Об устройстве';

  @override
  String get devicesSendFiles => 'Отправить файлы';

  @override
  String get devicesShareFolder => 'Поделиться папкой';

  @override
  String get devicesWaitingApproval => 'Ожидает подтверждения';

  @override
  String devicesPausedFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'На паузе • $count файлов',
      many: 'На паузе • $count файлов',
      few: 'На паузе • $count файла',
      one: 'На паузе • 1 файл',
    );
    return '$_temp0';
  }

  @override
  String devicesFailedReceived(int failed, int committed) {
    return 'ошибок: $failed • получено: $committed';
  }

  @override
  String devicesFailedSent(int failed, int committed) {
    return 'ошибок: $failed • отправлено: $committed';
  }

  @override
  String devicesFilesReceived(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Получено $count файлов',
      many: 'Получено $count файлов',
      few: 'Получено $count файла',
      one: 'Получен 1 файл',
    );
    return '$_temp0';
  }

  @override
  String devicesFilesSent(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Отправлено $count файлов',
      many: 'Отправлено $count файлов',
      few: 'Отправлено $count файла',
      one: 'Отправлен 1 файл',
    );
    return '$_temp0';
  }

  @override
  String devicesSwitchPause(String name) {
    return 'Приостановить $name';
  }

  @override
  String devicesSwitchResume(String name) {
    return 'Возобновить $name';
  }

  @override
  String get deviceDetailTitle => 'Устройство';

  @override
  String get deviceDetailNotFound => 'Устройство не найдено';

  @override
  String get deviceDetailNotFoundSub => 'Возможно, оно уже удалено.';

  @override
  String get deviceDetailEditAliasTitle => 'Имя устройства';

  @override
  String deviceDetailEditAliasBody(String name) {
    return 'Задайте локальное имя для «$name» на этом устройстве (оставьте пустым для сброса).';
  }

  @override
  String get deviceDetailAliasLabel => 'Псевдоним';

  @override
  String deviceDetailAliasUpdated(String name) {
    return 'Переименовано в «$name»';
  }

  @override
  String deviceDetailAliasCleared(String name) {
    return 'Имя сброшено на «$name»';
  }

  @override
  String get deviceDetailReorgTitle => 'Перенести сохранённые файлы?';

  @override
  String deviceDetailReorgBody(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count входящих синхронизаций используют имя устройства в структуре папок.',
      many:
          '$count входящих синхронизаций используют имя устройства в структуре папок.',
      few:
          '$count входящие синхронизации используют имя устройства в структуре папок.',
      one: '1 входящая синхронизация использует имя устройства в структуре папок.',
    );
    return '$_temp0\n\nПрименить только к новым файлам или перенести уже сохранённые?';
  }

  @override
  String get deviceDetailFutureOnly => 'Только для новых';

  @override
  String get deviceDetailReorgConfirm => 'Перенести файлы';

  @override
  String deviceDetailReorgPartial(int started, int failed) {
    return 'Запущена проверка: $started (ошибок запуска: $failed)';
  }

  @override
  String get deviceDetailReorgFailed => 'Не удалось запустить перенос файлов';

  @override
  String get deviceDetailReorgStarted =>
      'Проверка сохранённых файлов для нового имени…';

  @override
  String get deviceDetailAddressTitle => 'Сетевой адрес вручную';

  @override
  String get deviceDetailAddressLabel => 'Адрес (IP:Порт)';

  @override
  String deviceDetailAddressUpdated(String peer) {
    return 'Адрес обновлён для $peer';
  }

  @override
  String deviceDetailRevokeTitle(String peer) {
    return 'Отозвать доверие у $peer?';
  }

  @override
  String get deviceDetailRevokeBody =>
      'Синхронизация остановится до повторного сопряжения. Сохранённые файлы не удаляются.';

  @override
  String get deviceDetailRevokeButton => 'Отозвать доверие';

  @override
  String deviceDetailRevokedSnack(String peer) {
    return 'Доверие к $peer отозвано';
  }

  @override
  String get deviceDetailConnectedDirect => 'Подключено через Direct Link';

  @override
  String get deviceDetailConnectedWifi => 'Подключено по Wi-Fi';

  @override
  String get deviceDetailCheckingConn => 'Проверка связи…';

  @override
  String get deviceDetailOfflineStatus => 'Сейчас недоступно';

  @override
  String get deviceDetailRevokedStatus =>
      'Доверие отозвано • Соединения заблокированы';

  @override
  String get deviceDetailSectionIdentity => 'Устройство';

  @override
  String deviceDetailOriginalName(String name) {
    return 'Исходное имя: $name';
  }

  @override
  String get deviceDetailEditNickname => 'Изменить имя';

  @override
  String get deviceDetailSetNickname => 'Задать имя';

  @override
  String get deviceDetailClearNickname => 'Сбросить имя';

  @override
  String deviceDetailPairedAt(String date) {
    return 'Связано: $date';
  }

  @override
  String get deviceDetailSectionConnectivity => 'Подключение';

  @override
  String get deviceDetailNoAddress => 'Адрес не сохранён';

  @override
  String deviceDetailFreeStorage(String size) {
    return 'Свободно: $size';
  }

  @override
  String deviceDetailFirewallWarn(String endpoint, String peer) {
    return 'Найдено в Wi-Fi ($endpoint), но подключиться не удалось. Проверьте настройки брандмауэра на $peer.';
  }

  @override
  String get deviceDetailLocalNetwork => 'локальной сети';

  @override
  String get deviceDetailCheckNow => 'Проверить';

  @override
  String get deviceDetailEditAddress => 'Адрес вручную';

  @override
  String get deviceDetailHostDirect => 'Создать Direct Link';

  @override
  String get deviceDetailScanDirect => 'Сканировать Direct QR';

  @override
  String deviceDetailSectionFolders(String peer) {
    return 'Папки с $peer';
  }

  @override
  String deviceDetailNoFolders(String peer) {
    return 'Синхронизируемых папок с $peer пока нет.';
  }

  @override
  String deviceDetailSendOnceTo(String peer) {
    return 'Отправить файлы разово на $peer';
  }

  @override
  String deviceDetailShareWith(String peer) {
    return 'Поделиться папкой с $peer';
  }

  @override
  String get deviceDetailSectionTrust => 'Доверие и безопасность';

  @override
  String get deviceDetailRevokedCardTitle => 'Доверие отозвано';

  @override
  String get deviceDetailRevokeCardTitle => 'Отозвать доверие';

  @override
  String get deviceDetailRevokedCardBody =>
      'Удалите устройство и его синхронизации. Сохранённые файлы не удаляются.';

  @override
  String get deviceDetailRevokeCardBody =>
      'Останавливает все синхронизации с этим устройством. Сохранённые файлы не удаляются.';

  @override
  String deviceDetailRuleSubtitle(String state, String files) {
    return '$state • $files';
  }

  @override
  String get pairTitle => 'Связать устройство';

  @override
  String pairPairedWith(String peer) {
    return 'Устройство $peer связано!';
  }

  @override
  String pairDeclinedFrom(String peer) {
    return 'Запрос от $peer отклонён';
  }

  @override
  String get pairDirectAndroidOnly =>
      'QR-коды Direct Link работают только на Android.';

  @override
  String get pairOwnCodeError =>
      'Это код вашего устройства. Отсканируйте или вставьте код другого устройства.';

  @override
  String get pairInvalidCode => 'Некорректный код приглашения.';

  @override
  String pairConnectedDirect(String peer) {
    return 'Прямое подключение к $peer!';
  }

  @override
  String pairDirectWarning(String peer, String warning) {
    return 'Связано с $peer, но Direct Link не запустился: $warning';
  }

  @override
  String pairPairedAndDirect(String peer) {
    return 'Связано и подключено напрямую к $peer!';
  }

  @override
  String pairPeerDeclined(String peer) {
    return '$peer отклонил запрос';
  }

  @override
  String get pairSessionExpired =>
      'Срок действия кода истёк. Попробуйте снова.';

  @override
  String get pairClipboardEmpty => 'Буфер обмена пуст';

  @override
  String get pairScannerUnavailable =>
      'Камера недоступна. Вставьте код приглашения ниже.';

  @override
  String pairConfirmCode(String peer) {
    return 'Убедитесь, что этот 6-значный код совпадает на $peer:';
  }

  @override
  String get pairScannedQrCode => 'Ваш QR отсканирован. Код безопасности:';

  @override
  String get pairCodesMatchTrust => 'Коды совпадают — доверять';

  @override
  String get pairTrustDevice => 'Доверять устройству';

  @override
  String get pairTabShowQr => 'Мой QR';

  @override
  String get pairTabAddDevice => 'Добавить';

  @override
  String get pairPreparingTitle => 'Подготовка кода…';

  @override
  String get pairPreparingSub => 'Запуск сетевой службы…';

  @override
  String get pairQrCaption =>
      'Отсканируйте на другом устройстве, затем нажмите «Доверять» здесь';

  @override
  String get pairQrCaptionSimple =>
      'Отсканируйте или вставьте на другом устройстве';

  @override
  String get pairMySecurityCode => 'Мой код безопасности';

  @override
  String get pairInviteCopied => 'Код приглашения скопирован';

  @override
  String get pairCopyInvite => 'Скопировать код';

  @override
  String get pairRefreshQrTooltip => 'Обновить QR-код';

  @override
  String get pairQrHelper =>
      'После сканирования запрос подтверждения появится вверху этого экрана.';

  @override
  String pairSuccessBanner(String peer) {
    return 'Связано с $peer! Можно сразу начинать обмен.';
  }

  @override
  String pairVerifyWith(String peer) {
    return 'Сверьте код с $peer';
  }

  @override
  String pairWaitingForTrust(String peer) {
    return 'Ожидаем подтверждения на $peer…';
  }

  @override
  String get pairVerifyBothScreens =>
      'Убедитесь, что на обоих экранах один код:';

  @override
  String get pairScanQrButton => 'Сканировать QR-код';

  @override
  String get pairNearbyTitle => 'Рядом в Wi-Fi';

  @override
  String get pairNoNearby =>
      'Рядом устройств в Wi-Fi не найдено. Нажмите «Поиск» или используйте QR / код.';

  @override
  String get pairPasteSectionTitle => 'Вставить код приглашения';

  @override
  String get pairPasteHint => 'Вставьте код приглашения сюда';

  @override
  String get pairVerifyIdentityTitle => 'Проверка устройства';

  @override
  String get pairNoAddress => 'Без адреса';

  @override
  String pairCheckMatchesOn(String peer) {
    return 'Сверьте этот код на $peer';
  }

  @override
  String get directLinkActiveSnack =>
      'Direct Link активен — можно подключать второй телефон';

  @override
  String get directLinkEndedSnack => 'Direct Link завершён';

  @override
  String directLinkPairedSnack(String peer) {
    return 'Связано с $peer через Direct Link!';
  }

  @override
  String directLinkConnectedSnack(String peer) {
    return 'Подключено к $peer';
  }

  @override
  String get directLinkInvalidQr =>
      'Это не QR-код Direct Link. Отсканируйте QR в разделе «Создать» на другом телефоне.';

  @override
  String directLinkSetupFailed(String peer, String warning) {
    return 'Связано с $peer, но Direct Link не настроился: $warning';
  }

  @override
  String get directLinkQrExpired =>
      'QR-код истёк. Обновите его на другом телефоне и повторите.';

  @override
  String get directLinkTabHost => 'Создать';

  @override
  String get directLinkTabJoin => 'Подключиться';

  @override
  String get directLinkIntroTitle => 'Обмен с телефона на телефон без Wi-Fi';

  @override
  String get directLinkIntroBody =>
      'Запустите приватное прямое соединение. Связанные телефоны подключаются в одно касание; новые сканируют QR один раз.';

  @override
  String get directLinkStarting => 'Запуск Direct Link…';

  @override
  String get directLinkStart => 'Запустить Direct Link';

  @override
  String directLinkConnectedPeer(String peer) {
    return 'Подключено • $peer';
  }

  @override
  String directLinkConnectedCount(String devices) {
    return 'Подключено • $devices';
  }

  @override
  String get directLinkWaiting => 'Direct Link активен • Ожидание телефона…';

  @override
  String directLinkIdleNote(String ssid) {
    return '$ssid • Отключится через 10 мин простоя';
  }

  @override
  String get directLinkNewDeviceQr => 'Новое устройство? Отсканируйте QR';

  @override
  String get directLinkPairedTapHint =>
      'Связанные телефоны могут нажать «Подключить напрямую» без сканирования.';

  @override
  String get directLinkRefreshQr => 'Обновить QR';

  @override
  String get directLinkEndButton => 'Завершить Direct Link';

  @override
  String directLinkConnectedTo(String peer) {
    return 'Подключено к $peer';
  }

  @override
  String get directLinkHostFallback => 'хосту';

  @override
  String get directLinkReadyHint =>
      'Теперь можно перейти в «Ленту» или «Папки» для передачи файлов.';

  @override
  String get directLinkQuickReconnect => 'Быстрое переподключение';

  @override
  String get directLinkReconnectHint =>
      'Запустите Direct Link на другом телефоне, затем нажмите «Подключить напрямую».';

  @override
  String get directLinkScanTitle => 'Сканировать QR Direct Link';

  @override
  String get directLinkOrJoinQr => 'Или подключить новое устройство по QR';

  @override
  String get directLinkScanBody =>
      'Отсканируйте QR в разделе «Создать» на другом телефоне.';

  @override
  String get directLinkScanButton => 'Сканировать QR Direct Link';

  @override
  String get directLinkHideManual => 'Скрыть ручной ввод';

  @override
  String get directLinkShowManual => 'Ввести код вручную';

  @override
  String get directLinkCodeLabel => 'Код Direct Link';

  @override
  String get directLinkCodeHint => 'Вставьте код Direct Link';

  @override
  String get directLinkJoinWithCode => 'Подключиться по коду';

  @override
  String syncSyncedWithBytes(int count, String bytes) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Передано $count файлов ($bytes)',
      many: 'Передано $count файлов ($bytes)',
      few: 'Передано $count файла ($bytes)',
      one: 'Передан 1 файл ($bytes)',
    );
    return '$_temp0';
  }

  @override
  String syncSyncedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Передано $count файлов',
      many: 'Передано $count файлов',
      few: 'Передано $count файла',
      one: 'Передан 1 файл',
    );
    return '$_temp0';
  }

  @override
  String syncDeclinedSnack(String name) {
    return 'Отклонено: «$name»';
  }

  @override
  String get syncMissingCleared => 'Уведомление скрыто.';

  @override
  String get syncNoticeDismissed => 'Уведомление скрыто.';

  @override
  String syncRequestedMissing(String peer) {
    return 'Запрошены недостающие файлы у $peer';
  }

  @override
  String get syncFilterAll => 'Вся активность';

  @override
  String syncFilterAttention(int count) {
    return 'Требует внимания ($count)';
  }

  @override
  String get syncTransferFallback => 'Передача';

  @override
  String syncWantsToShare(String peer, String name) {
    return '$peer хочет поделиться «$name»';
  }

  @override
  String get syncMovingFilesSnack =>
      'Перенос сохранённых файлов в новую папку…';

  @override
  String get syncLoadEarlier => 'Загрузить ранние события';

  @override
  String get syncEmptyAttentionTitle => 'Всё в порядке';

  @override
  String get syncEmptyActivityTitle => 'Событий пока нет';

  @override
  String get syncEmptyAttentionSub => 'Нет запросов, ошибок или уведомлений.';

  @override
  String get syncEmptyNoPeersSub =>
      'Сначала свяжите второе устройство в сети, затем выберите папку.';

  @override
  String get syncEmptyNoRulesSub =>
      'Создайте синхронизацию, чтобы передавать файлы напрямую между устройствами.';

  @override
  String get syncShowAllActivity => 'Показать всю активность';

  @override
  String get syncPairADevice => 'Связать устройство';

  @override
  String get syncCreateFirst => 'Создать синхронизацию';

  @override
  String foldersMovingSnack(String name, String path) {
    return 'Перенос «$name» в $path…';
  }

  @override
  String get foldersAppPrivateTitle => 'Внутреннее хранилище приложения';

  @override
  String get foldersAppPrivateBody =>
      'Файловые менеджеры не видят внутреннее хранилище приложения. Перенесите эту синхронизацию в общую папку (например, Download/ORCSync), чтобы открывать файлы напрямую.';

  @override
  String foldersUpToDateDevices(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Папка актуальна на $count устройствах',
      many: 'Папка актуальна на $count устройствах',
      few: 'Папка актуальна на $count устройствах',
      one: 'Папка актуальна на 1 устройстве',
    );
    return '$_temp0';
  }

  @override
  String foldersSyncedDevices(String files, String devices) {
    return 'Передано $files на $devices';
  }

  @override
  String get foldersMixedFilters => 'Разные фильтры файлов';

  @override
  String foldersFilterAll(int count) {
    return 'Все ($count)';
  }

  @override
  String foldersFilterReceiving(int count) {
    return 'Входящие ($count)';
  }

  @override
  String foldersFilterSending(int count) {
    return 'Исходящие ($count)';
  }

  @override
  String get foldersEmptyTitle => 'Синхронизируемых папок пока нет';

  @override
  String get foldersEmptySub =>
      'Поделитесь папкой или примите входящий обмен от связанного устройства.';

  @override
  String foldersFailedSynced(int failed, int committed) {
    return 'ошибок: $failed • передано: $committed';
  }

  @override
  String foldersFilesSynced(String files) {
    return 'передано: $files';
  }

  @override
  String foldersViewDevice(String peer) {
    return 'Открыть $peer';
  }

  @override
  String get foldersAppPrivatePill => 'Внутренняя папка';

  @override
  String foldersMissingLocalPill(int count) {
    return 'Не найдено файлов: $count';
  }

  @override
  String get foldersOutOfSyncPill => 'Нужен перенос';

  @override
  String get wizardAddFolderTitle => 'Добавить папку';

  @override
  String get wizardFolderLabel => 'Название';

  @override
  String get wizardDefaultFolderLabel => 'Фото';

  @override
  String get wizardFolderPath => 'Путь к папке';

  @override
  String get wizardAddFileTitle => 'Добавить файл';

  @override
  String get wizardFilePath => 'Путь к файлу';

  @override
  String wizardSentOneTime(String title, String peer) {
    return 'Отправлено «$title» на $peer';
  }

  @override
  String wizardSavedOneTimeOffline(String title, String peer, String detail) {
    return 'Передача «$title» сохранена, но $peer недоступен ($detail)';
  }

  @override
  String wizardSentInvite(String title, String peer) {
    return 'Приглашение «$title» отправлено на $peer';
  }

  @override
  String wizardSavedSyncOffline(String title, String peer, String detail) {
    return 'Синхронизация «$title» сохранена, но $peer недоступен ($detail)';
  }

  @override
  String get wizardTitleOneTime => 'Отправить файлы разово';

  @override
  String get wizardTitleContinuous => 'Новая синхронизация';

  @override
  String get wizardModeContinuous => 'Отправлять из';

  @override
  String get wizardModeOneTime => 'Разовая отправка';

  @override
  String get wizardModeOneTimeHint => 'Отправить выбранные файлы один раз.';

  @override
  String get wizardModeContinuousHint =>
      'Постоянно отправлять новые файлы из папки.';

  @override
  String get wizardSectionDevice => 'Получатель';

  @override
  String get wizardNoPeersSub => 'Сначала свяжите устройство.';

  @override
  String get wizardSectionFiles => 'Файлы для отправки';

  @override
  String get wizardChooseFiles => 'Выбрать файлы';

  @override
  String get wizardAddMore => 'Добавить ещё';

  @override
  String get wizardNoFilesTitle => 'Файлы не выбраны';

  @override
  String get wizardNoFilesSub =>
      'Выберите файлы на этом устройстве для отправки.';

  @override
  String get wizardRemoveFile => 'Убрать файл';

  @override
  String wizardFilesSelected(String files) {
    return 'Выбрано: $files';
  }

  @override
  String get wizardSectionTransferName => 'Название передачи (необязательно)';

  @override
  String get wizardTransferNameLabel => 'Название';

  @override
  String get wizardTransferNameHint => 'например, Презентация';

  @override
  String get wizardSectionFolder => 'Исходная папка';

  @override
  String get wizardPickFolder => 'Выбрать папку';

  @override
  String get wizardNoFoldersTitle => 'Папки не добавлены';

  @override
  String get wizardNoFoldersSub => 'Выберите папку на этом устройстве.';

  @override
  String get wizardSectionSyncName => 'Название синхронизации';

  @override
  String get wizardSyncNameHint => 'например, Фото с камеры';

  @override
  String get wizardSectionWhichFiles => 'Какие файлы';

  @override
  String get wizardCustomExtLabel => 'Расширения файлов (необязательно)';

  @override
  String get wizardCustomExtHint =>
      'Пусто для всех файлов, или напр. jpg, png, mp4';

  @override
  String get wizardSectionStartingPoint => 'С чего начать';

  @override
  String get wizardIncludeExisting => 'Текущие и новые';

  @override
  String get wizardNewOnly => 'Только новые';

  @override
  String get wizardWhenRenamed => 'При переименовании файла';

  @override
  String get wizardRenameUpdate => 'Переименовать';

  @override
  String get wizardRenameCopy => 'Копировать';

  @override
  String get wizardRenameKeep => 'Оставить старое';

  @override
  String get wizardRenameSummaryUpdate => 'Переименовывать копию';

  @override
  String get wizardRenameSummaryCopy => 'Сохранять как новый файл';

  @override
  String get wizardRenameSummaryKeep => 'Оставлять старое имя';

  @override
  String get wizardExpiresIn => 'Срок приглашения';

  @override
  String get wizardExpires24h => '24 часа';

  @override
  String get wizardExpires7d => '7 дней';

  @override
  String get wizardExpires30d => '30 дней';

  @override
  String get wizardSendInvite => 'Отправить приглашение';

  @override
  String get approveDestPathTitle => 'Папка назначения';

  @override
  String get approveDestPathLabel => 'Путь к папке назначения';

  @override
  String get approveUseFolder => 'Выбрать папку';

  @override
  String approveSavedPreset(String name) {
    return 'Пресет «$name» сохранён';
  }

  @override
  String get approveChooseFolderFirst =>
      'Сначала выберите папку назначения на этом устройстве.';

  @override
  String approveAccepted(String name) {
    return 'Принято: «$name».';
  }

  @override
  String approveAcceptedDefaultWarn(String name, String warning) {
    return 'Принято «$name», но не удалось сохранить папку по умолчанию ($warning)';
  }

  @override
  String get approveDeclined => 'Запрос отклонён';

  @override
  String get approveNoFolderSelected => 'Папка не выбрана';

  @override
  String get approveTitleOneTime => 'Входящая разовая передача';

  @override
  String get approveTitleContinuous => 'Входящий запрос синхронизации';

  @override
  String get approveAcceptReceive => 'Принять и получить';

  @override
  String get approveAcceptStart => 'Принять и запустить';

  @override
  String approveSentOnceBy(String peer) {
    return 'Разовая отправка от $peer';
  }

  @override
  String approveSharedBy(String peer) {
    return 'Отправитель: $peer';
  }

  @override
  String get approveAutoCompletes => 'Завершится после получения';

  @override
  String get approveExistingAndNew => 'Текущие и новые файлы';

  @override
  String get contractDestDialogTitle => 'Папка назначения';

  @override
  String get contractDestDialogLabel =>
      'Папка назначения (пусто — по умолчанию)';

  @override
  String get contractEditAliasTitle => 'Переименовать синхронизацию';

  @override
  String contractEditAliasBody(String name) {
    return 'Задайте локальное название для «$name» (пусто для сброса).';
  }

  @override
  String get contractAliasLabel => 'Название';

  @override
  String contractRenamedSnack(String name) {
    return 'Переименовано в «$name»';
  }

  @override
  String contractAliasCleared(String name) {
    return 'Восстановлено название «$name»';
  }

  @override
  String get contractStopTitle => 'Остановить синхронизацию навсегда?';

  @override
  String get contractStopBody =>
      'Синхронизация остановится на обоих устройствах. Сохранённые файлы не удаляются.';

  @override
  String get contractStopButton => 'Остановить навсегда';

  @override
  String get contractStoppedSnack => 'Синхронизация остановлена';

  @override
  String get contractDeleteTitle => 'Удалить синхронизацию?';

  @override
  String contractDeleteBody(String name) {
    return 'Убрать «$name» с этого устройства? Сохранённые файлы не удаляются.';
  }

  @override
  String contractDeletedSnack(String name) {
    return 'Удалено: «$name»';
  }

  @override
  String contractMissingFoundSnack(int count) {
    return 'Не найдено в прежних папках: $count';
  }

  @override
  String get contractUpdatedDefaultSnack =>
      'Новые файлы будут сохраняться в папку по умолчанию';

  @override
  String get contractUpdatedDestSnack =>
      'Папка назначения обновлена для новых файлов';

  @override
  String get contractUpdatedRulesSnack =>
      'Папка и сортировка обновлены для новых файлов';

  @override
  String contractRefreshTitle(String peer) {
    return 'Запросить недостающие файлы у $peer?';
  }

  @override
  String contractRefreshBody(int count, String peer) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count сохранённых файлов отсутствуют локально.',
      many: '$count сохранённых файлов отсутствуют локально.',
      few: '$count сохранённых файла отсутствуют локально.',
      one: '1 сохранённый файл отсутствует локально.',
    );
    return '$_temp0 Попросить $peer отправить их заново? Если устройство не в сети, загрузка начнётся после подключения.';
  }

  @override
  String get contractRefreshButton => 'Запросить файлы';

  @override
  String contractRefreshSent(String peer) {
    return 'Запрос отправлен на $peer';
  }

  @override
  String contractRefreshQueuedSnack(String peer) {
    return 'В очереди — $peer отправит файлы при подключении';
  }

  @override
  String contractRefreshNoneAvail(String peer) {
    return 'Недостающие файлы больше недоступны без изменений на $peer';
  }

  @override
  String contractRefreshStarting(int available, int total, String peer) {
    return 'Восстановление $available из $total файлов от $peer…';
  }

  @override
  String get contractTitle => 'О синхронизации';

  @override
  String get contractNotFound => 'Синхронизация не найдена';

  @override
  String get contractNotFoundSub => 'Этой синхронизации больше нет.';

  @override
  String contractDefaultSuffix(String path) {
    return '$path (по умолчанию)';
  }

  @override
  String get contractSaveChanges => 'Сохранить изменения';

  @override
  String get contractMoveCancelled => 'Перенос отменён';

  @override
  String get contractSourceFolder => 'Исходная папка';

  @override
  String get contractReceiverLayout => 'Схема сохранения';

  @override
  String contractOrganizedPrivately(String peer) {
    return 'Сортируется приватно на $peer';
  }

  @override
  String contractSendingTo(String peer) {
    return 'Отправка на $peer';
  }

  @override
  String contractReceivingFrom(String peer) {
    return 'Получение от $peer';
  }

  @override
  String contractOriginalName(String name) {
    return 'Исходное название: $name';
  }

  @override
  String contractProgressSummary(String synced, int pending) {
    return 'передано: $synced • в очереди: $pending';
  }

  @override
  String get contractUpToDate => 'Всё уже актуально';

  @override
  String contractInviteSent(String peer) {
    return 'Приглашение отправлено на $peer';
  }

  @override
  String get contractResendInvite => 'Отправить снова';

  @override
  String get contractStopSub =>
      'Остановить синхронизацию на обоих устройствах. Сохранённые файлы не пострадают.';

  @override
  String get contractDeleteTileTitle => 'Удалить синхронизацию';

  @override
  String get contractDeleteTileSub =>
      'Убрать из списка. Сохранённые файлы останутся на месте.';

  @override
  String get contractTechDetails => 'Технические детали';

  @override
  String get contractSyncId => 'ID синхронизации';

  @override
  String get contractProtocol => 'Протокол';

  @override
  String get presetsTitle => 'Пресеты сортировки';

  @override
  String get presetsCreatedSnack => 'Пресет создан';

  @override
  String get presetsUpdatedSnack => 'Пресет обновлён';

  @override
  String presetsDeleteTitle(String name) {
    return 'Удалить «$name»?';
  }

  @override
  String get presetsDeleteBody =>
      'Пресет будет удалён. Действующие синхронизации и файлы не затронуты.';

  @override
  String presetsDeletedSnack(String name) {
    return 'Удалено: «$name»';
  }

  @override
  String get presetsRestoreTitle => 'Сбросить пресеты?';

  @override
  String get presetsRestoreBody =>
      'Восстановит 4 стандартных пресета. Действующие синхронизации не затронуты.';

  @override
  String get presetsRestoredSnack => 'Стандартные пресеты восстановлены';

  @override
  String get presetsNewButton => 'Новый пресет';

  @override
  String get presetsEmptyTitle => 'Пресетов пока нет';

  @override
  String get presetsEmptySub =>
      'Создайте свой пресет или восстановите стандартные.';

  @override
  String get presetsIntro =>
      'Пресеты сортируют входящие файлы в одно касание и хранятся приватно на этом устройстве.';

  @override
  String get presetsEditTooltip => 'Изменить пресет';

  @override
  String get presetsDeleteTooltip => 'Удалить пресет';

  @override
  String get presetEditorPhoto => 'Фото';

  @override
  String get presetEditorVideo => 'Видео';

  @override
  String get presetEditorDocument => 'Документ';

  @override
  String get presetEditorNoDate => 'Без даты';

  @override
  String get presetEditorEmptyTemplate => 'Укажите шаблон пути';

  @override
  String get presetEditorFolderPathOpt => 'Путь к папке (необязательно)';

  @override
  String get presetEditorUsePath => 'Выбрать папку';

  @override
  String get presetEditorDiscardTitle => 'Отменить изменения?';

  @override
  String get presetEditorDiscardBody =>
      'Несохранённые изменения будут потеряны.';

  @override
  String get presetEditorKeepEditing => 'Продолжить';

  @override
  String get presetEditorApplyReturn => 'Применить';

  @override
  String get presetEditorEnterName => 'Введите название пресета';

  @override
  String get presetEditorTitleNew => 'Новый пресет';

  @override
  String get presetEditorTitleEdit => 'Изменить пресет';

  @override
  String get presetEditorTitleApprove => 'Настроить сортировку';

  @override
  String get presetEditorTitleContract => 'Папка и сортировка';

  @override
  String get presetEditorSavePreset => 'Сохранить пресет';

  @override
  String get presetEditorApplyRules => 'Применить';

  @override
  String get presetEditorSaveAsTitle => 'Сохранить как пресет';

  @override
  String get presetEditorSaveAsSub =>
      'Использовать эту схему для будущих синхронизаций';

  @override
  String get presetEditorSectionDetails => 'Параметры пресета';

  @override
  String get presetEditorNameLabel => 'Название';

  @override
  String get presetEditorNameHint => 'например, Домашние фото';

  @override
  String get presetEditorSubLabel => 'Короткое описание (необязательно)';

  @override
  String get presetEditorSubHint => 'например, Фото по месяцам и устройствам';

  @override
  String get presetEditorIconLabel => 'Иконка';

  @override
  String get presetEditorDefaultFolder => 'Папка по умолчанию (необязательно)';

  @override
  String get presetEditorDestFolder => 'Папка назначения';

  @override
  String get presetEditorSafLabel => 'Папка (нажмите «Обзор»)';

  @override
  String get presetEditorDesktopLabel =>
      'Путь к папке (пусто — автоматическая подпапка)';

  @override
  String get presetEditorSafHint => 'Нажмите «Обзор», чтобы выбрать папку';

  @override
  String get presetEditorClearFolder => 'Очистить папку';

  @override
  String get presetEditorSectionPattern => 'Схема папок и имён';

  @override
  String presetEditorPatternHint(String example) {
    return 'Подстановки работают в папках и именах файлов, например: $example.';
  }

  @override
  String get presetEditorTemplateLabel => 'Шаблон';

  @override
  String get presetEditorLivePreview => 'Предпросмотр';

  @override
  String get presetEditorTimezoneLabel => 'Часовой пояс';

  @override
  String get presetEditorTimezoneHint => 'UTC или Europe/Moscow';

  @override
  String get presetEditorFallbackLabel => 'Шаблон, если даты нет';

  @override
  String get presetEditorManageTypes => 'Типы файлов';

  @override
  String get presetEditorManageTypesSub =>
      'Настройте, какие расширения относятся к каждому типу';

  @override
  String get fileTypesTitle => 'Типы файлов';

  @override
  String get fileTypesEnterName =>
      'Введите название (например, Фото, RAW, Документы)';

  @override
  String fileTypesSavedSnack(String name) {
    return 'Сохранено: «$name»';
  }

  @override
  String get fileTypesReassignTitle => 'Перенести расширение?';

  @override
  String fileTypesReassignBody(String message, String name) {
    return '$message.\n\nПеренести его в «$name»?';
  }

  @override
  String get fileTypesReassignButton => 'Перенести';

  @override
  String fileTypesRenameFallback(String name) {
    return 'Переименовать «$name»';
  }

  @override
  String fileTypesEditTitle(String name) {
    return 'Изменить «$name»';
  }

  @override
  String get fileTypesAddTitle => 'Новый тип файлов';

  @override
  String get fileTypesCategoryLabel => 'Название категории';

  @override
  String get fileTypesCategoryHint => 'например, Фото, Видео, RAW, Документы';

  @override
  String get fileTypesExtLabel => 'Расширения файлов';

  @override
  String get fileTypesExtHint => 'например, cr3, dng, nef, arw';

  @override
  String get fileTypesMediaLabel => 'Медиа-типы (необязательно)';

  @override
  String get fileTypesMediaHint => 'например, image/x-canon-cr3, image/*';

  @override
  String get fileTypesFallbackHelper =>
      'Для файлов, не попавших в другие типы. Можно переименовать папку (например, OTHER → Прочее).';

  @override
  String fileTypesDeleteTitle(String name) {
    return 'Удалить «$name»?';
  }

  @override
  String get fileTypesDeleteBody =>
      'Будущие файлы этого типа попадут в OTHER. Уже сохранённые файлы не перемещаются.';

  @override
  String fileTypesDeletedSnack(String name) {
    return 'Удалено: «$name»';
  }

  @override
  String get fileTypesRestoreTitle => 'Сбросить типы файлов?';

  @override
  String get fileTypesRestoreBody =>
      'Восстановит стандартные типы и удалит пользовательские. Сохранённые файлы не затронуты.';

  @override
  String get fileTypesRestoredSnack => 'Стандартные типы файлов восстановлены';

  @override
  String get fileTypesAddButton => 'Добавить';

  @override
  String get fileTypesIntro =>
      'Группируйте расширения файлов в папки-категории. Применяется только к новым файлам.';

  @override
  String get fileTypesFallbackBadge => 'Все остальные файлы';

  @override
  String fileTypesEditTooltip(String name) {
    return 'Изменить $name';
  }

  @override
  String fileTypesRenameTooltip(String name) {
    return 'Переименовать $name';
  }

  @override
  String fileTypesDeleteTooltip(String name) {
    return 'Удалить $name';
  }

  @override
  String get logsTitle => 'Журнал работы';

  @override
  String logsSavedSnack(String path) {
    return 'Журнал сохранён: $path';
  }

  @override
  String get logsExportCancelled => 'Экспорт отменён';

  @override
  String logsExportError(String error) {
    return 'Не удалось экспортировать журнал: $error';
  }

  @override
  String get logsCopiedSnack => 'Журнал скопирован';

  @override
  String get logsDownloadButton => 'Экспорт';

  @override
  String get logsCopyTooltip => 'Скопировать журнал';

  @override
  String get logsClearTooltip => 'Очистить экран';

  @override
  String get logsFilterAll => 'Все';

  @override
  String get logsFilterInfo => 'Инфо';

  @override
  String get logsFilterWarnError => 'Ошибки';

  @override
  String get logsFollow => 'Автопрокрутка';

  @override
  String get logsSearchHint => 'Поиск по журналу (напр. sync, error)…';

  @override
  String get logsEmptyTitle => 'Записей нет';

  @override
  String get logsEmptySub => 'События, передачи и ошибки появятся здесь.';

  @override
  String get settingsTitle => 'Настройки';

  @override
  String get settingsSectionDevice => 'Это устройство';

  @override
  String get settingsDeviceName => 'Имя устройства';

  @override
  String get settingsDeviceNameLabel => 'Имя, видимое другим устройствам';

  @override
  String get settingsDeviceNameUpdated => 'Имя устройства обновлено';

  @override
  String get settingsNetworkAddress => 'Сетевой адрес';

  @override
  String get settingsAddressCopied => 'Адрес скопирован';

  @override
  String get settingsDeviceId => 'ID устройства';

  @override
  String get settingsDeviceIdCopied => 'ID устройства скопирован';

  @override
  String get settingsListeningPort => 'Сетевой порт';

  @override
  String get settingsPortDialogBody =>
      'Оставьте пустым для автовыбора или задайте фиксированный порт (напр. 49210).';

  @override
  String get settingsPortFieldLabel => 'Порт (необязательно)';

  @override
  String get settingsPortHint => 'Автоматически';

  @override
  String get settingsPortInvalid => 'Укажите порт от 1024 до 65535';

  @override
  String get settingsPortAutoSnack => 'Включён автоматический порт';

  @override
  String settingsPortFixedSnack(int port) {
    return 'Используется порт $port';
  }

  @override
  String settingsPortFixed(int port) {
    return 'Фиксированный ($port)';
  }

  @override
  String get settingsPortDefault => 'По умолчанию (49210)';

  @override
  String get settingsWifiDiscovery => 'Поиск в Wi-Fi';

  @override
  String get settingsWifiDiscoverySub =>
      'Автоматически находит устройства поблизости в Wi-Fi';

  @override
  String get settingsSectionSync => 'Синхронизация';

  @override
  String get settingsAutoSync => 'Автосинхронизация в Wi-Fi';

  @override
  String get settingsAutoSyncSub =>
      'Синхронизировать автоматически в одной сети';

  @override
  String get settingsBackgroundPerm => 'Работа в фоне';

  @override
  String get settingsBackgroundAllowed =>
      'Разрешено — работает в фоновом режиме';

  @override
  String get settingsBackgroundRestricted =>
      'Ограничено энергосбережением — нажмите, чтобы разрешить';

  @override
  String get settingsResetDirectTitle => 'Сбросить ключи Direct Link';

  @override
  String get settingsResetDirectDialogTitle => 'Сбросить ключи Direct Link?';

  @override
  String get settingsResetDirectBody =>
      'Создаст новый QR-код Direct Link для этого телефона. Другим телефонам понадобится отсканировать его один раз.';

  @override
  String get settingsResetDirectSub =>
      'Создать новый QR-код Direct Link для этого телефона';

  @override
  String get settingsResetDirectButton => 'Сбросить';

  @override
  String get settingsResetDirectSnack =>
      'Ключи Direct Link обновлены. Покажите новый QR при следующем подключении.';

  @override
  String get settingsSectionStorage => 'Хранилище и сортировка';

  @override
  String get settingsDefaultFolder => 'Папка сохранения по умолчанию';

  @override
  String get settingsDefaultFolderUpdated =>
      'Папка по умолчанию обновлена для новых синхронизаций.';

  @override
  String get settingsDefaultFolderNotAvailable => 'Недоступно';

  @override
  String get settingsDefaultFolderNotSet =>
      'Не выбрана — укажите папку на устройстве для новых входящих синхронизаций.';

  @override
  String settingsDefaultFolderConfigured(String path, String freePart) {
    return '$path$freePart\nИспользуется для новых входящих синхронизаций.';
  }

  @override
  String settingsFreeSpace(String size) {
    return ' • свободно $size';
  }

  @override
  String get settingsAppPrivateOpenError =>
      'Эта папка во внутреннем хранилище приложения. Выберите общую папку.';

  @override
  String get settingsPresetsSubEmpty => 'Управление пресетами сортировки';

  @override
  String settingsPresetsSubCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count пресетов',
      many: '$count пресетов',
      few: '$count пресета',
      one: '1 пресет',
    );
    return '$_temp0';
  }

  @override
  String get settingsFileTypesSubEmpty => 'Настроить категории файлов';

  @override
  String get settingsSectionBackup => 'Резервная копия';

  @override
  String get settingsExportBackup => 'Экспорт копии';

  @override
  String get settingsExportBackupSub =>
      'Сохранить устройства и синхронизации в файл';

  @override
  String get settingsExportDialogBody =>
      'Сохраняет ключи этого устройства, связанные устройства и настройки синхронизации в файл.';

  @override
  String get settingsExportIncludeHistory => 'Включить историю';

  @override
  String get settingsExportIncludeHistorySub =>
      'Добавить записи о переданных файлах и ленту (файл будет больше)';

  @override
  String get settingsExportPassphraseLabel => 'Пароль (обязательно)';

  @override
  String get settingsExportPassphraseHint =>
      'Минимум 8 символов для шифрования ключа устройства';

  @override
  String get settingsExportButton => 'Экспортировать';

  @override
  String settingsExportedPathSnack(String path, String devices, String syncs) {
    return 'Копия сохранена в $path ($devices, $syncs)';
  }

  @override
  String settingsExportedSnack(String devices, String syncs) {
    return 'Копия экспортирована ($devices, $syncs)';
  }

  @override
  String get settingsImportBackup => 'Восстановить из копии';

  @override
  String get settingsImportBackupSub =>
      'Восстановить устройства и синхронизации из файла';

  @override
  String get settingsImportInvalid =>
      'Выбранный файл не является резервной копией ORCSync.';

  @override
  String settingsImportReadError(String error) {
    return 'Не удалось прочитать файл копии: $error';
  }

  @override
  String get settingsImportDialogTitle => 'Восстановить из копии?';

  @override
  String settingsImportFromDevice(String device) {
    return 'Копия с «$device»';
  }

  @override
  String settingsImportCounts(int peers, int syncs) {
    String _temp0 = intl.Intl.pluralLogic(
      peers,
      locale: localeName,
      other: '$peers устройств',
      many: '$peers устройств',
      few: '$peers устройства',
      one: '1 устройство',
    );
    String _temp1 = intl.Intl.pluralLogic(
      syncs,
      locale: localeName,
      other: '$syncs синхронизаций',
      many: '$syncs синхронизаций',
      few: '$syncs синхронизации',
      one: '1 синхронизация',
    );
    return '$_temp0, $_temp1';
  }

  @override
  String get settingsImportWithHistory => ' (с историей)';

  @override
  String get settingsImportWithoutHistory => ' (без истории)';

  @override
  String get settingsImportDialogBody =>
      'Заменит список устройств и синхронизаций на этом устройстве. Сохранённые файлы не удаляются.';

  @override
  String get settingsImportPassphraseLabel => 'Пароль копии';

  @override
  String get settingsImportButton => 'Восстановить';

  @override
  String settingsRestoredSnack(String devices, String syncs) {
    return 'Восстановлено: $devices и $syncs';
  }

  @override
  String settingsSyncCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count синхронизаций',
      many: '$count синхронизаций',
      few: '$count синхронизации',
      one: '1 синхронизация',
    );
    return '$_temp0';
  }

  @override
  String get settingsSectionAppearance => 'Оформление';

  @override
  String get settingsTheme => 'Тема';

  @override
  String get settingsThemeDark => 'Тёмная';

  @override
  String get settingsThemeLight => 'Светлая';

  @override
  String get settingsThemeSystem => 'Системная';

  @override
  String get settingsLanguage => 'Язык';

  @override
  String get settingsLanguageAuto => 'Авто';

  @override
  String get settingsLanguageFollowSystem => 'Как в системе';

  @override
  String get settingsSectionDiagnostics => 'Диагностика';

  @override
  String get settingsDiagnosticLogsSub =>
      'Просмотр, копирование и экспорт журнала';

  @override
  String get settingsQuitApp => 'Полностью закрыть ORCSync';

  @override
  String get settingsQuitAppSub => 'Остановить фоновую синхронизацию и выйти';

  @override
  String get settingsSectionAbout => 'О программе';

  @override
  String settingsAboutVersion(String appVersion, String coreVersion) {
    return 'ORCSync $appVersion • Ядро $coreVersion';
  }

  @override
  String get settingsAboutNote =>
      'Удаление файла у отправителя никогда не удаляет уже сохранённые копии у получателя.';

  @override
  String get settingsAboutPrivacyPolicy => 'Политика конфиденциальности';

  @override
  String get settingsAboutPrivacyPolicySub => 'orcsoftware.org/orcsync/privacy';

  @override
  String get settingsAboutWebsite => 'Сайт и поддержка';

  @override
  String get settingsAboutWebsiteSub => 'orcsoftware.org/orcsync';

  @override
  String get settingsAboutLicenses => 'Лицензии открытого ПО';

  @override
  String get settingsAboutLicensesSub => 'Уведомления о стороннем ПО';

  @override
  String settingsAboutLinkCopied(String url) {
    return 'Ссылка скопирована: $url';
  }

  @override
  String get suggestionPhotosVideos => 'Фото и видео';

  @override
  String get suggestionDocuments => 'Документы';

  @override
  String get suggestionTypeYearMonth => 'Тип файла / Год-Месяц';

  @override
  String get suggestionYearMonth => 'Год / Месяц';

  @override
  String get suggestionDateFilename => 'Дата в имени файла';

  @override
  String get suggestionTypeUnsorted => 'Тип файла / Без даты';

  @override
  String get suggestionUnsortedFolders => 'Без даты / Исходные папки';
}
