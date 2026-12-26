import 'package:material_ui/material_ui.dart';

/// Design tokens for the ORCSync Tactile v3 visual language (ADR-0007 D2).
///
/// Palette and surface tokens match `spec/mockups/orcsync-tactile-v3.html`.
@immutable
class OrcThemeTokens extends ThemeExtension<OrcThemeTokens> {
  final Brightness brightness;

  // Structural chrome & surfaces
  final Color scaffoldBg;
  final Color appBarBg;
  final Color railBg;
  final Color cardTop;
  final Color cardBottom;
  final Color cardInTop;
  final Color cardInBottom;
  final Color cardOutTop;
  final Color cardOutBottom;
  final Color wellBg;
  final Color wellDeepBg;

  // Borders & bevel highlights
  final Color borderSubtle;
  final Color borderStrong;
  final Color bevelHighlight;
  final Color bevelHighlightStrong;

  // Typography colors
  final Color textPrimary;
  final Color textSecondary;
  final Color textMuted;

  // Armor Olive (Outgoing / Active Nav / Selected)
  final Color oliveTop;
  final Color oliveMid;
  final Color oliveBot;
  final Color oliveLip;
  final Color oliveTint;
  final Color oliveBorder;
  final Color oliveText;
  final Color oliveOn;

  // Forged Amber (Incoming / Primary CTA / Active Transfer)
  final Color amberTop;
  final Color amberMid;
  final Color amberBot;
  final Color amberLip;
  final Color amberTint;
  final Color amberBorder;
  final Color amberText;
  final Color amberOn;

  // Neutral Steel (Secondary utility buttons)
  final Color steelTop;
  final Color steelBot;
  final Color steelLip;
  final Color steelBorder;

  // Status LEDs & semantic error/success tones
  final Color statusGreen;
  final Color statusGreenTint;
  final Color statusAmber;
  final Color statusRed;
  final Color statusRedTint;
  final Color statusRedBorder;
  final Color statusRedTop;
  final Color statusRedBot;
  final Color statusRedLip;

  // Shadows
  final Color cardLipShadow;
  final Color cardAmbientShadow;

  const OrcThemeTokens({
    required this.brightness,
    required this.scaffoldBg,
    required this.appBarBg,
    required this.railBg,
    required this.cardTop,
    required this.cardBottom,
    required this.cardInTop,
    required this.cardInBottom,
    required this.cardOutTop,
    required this.cardOutBottom,
    required this.wellBg,
    required this.wellDeepBg,
    required this.borderSubtle,
    required this.borderStrong,
    required this.bevelHighlight,
    required this.bevelHighlightStrong,
    required this.textPrimary,
    required this.textSecondary,
    required this.textMuted,
    required this.oliveTop,
    required this.oliveMid,
    required this.oliveBot,
    required this.oliveLip,
    required this.oliveTint,
    required this.oliveBorder,
    required this.oliveText,
    required this.oliveOn,
    required this.amberTop,
    required this.amberMid,
    required this.amberBot,
    required this.amberLip,
    required this.amberTint,
    required this.amberBorder,
    required this.amberText,
    required this.amberOn,
    required this.steelTop,
    required this.steelBot,
    required this.steelLip,
    required this.steelBorder,
    required this.statusGreen,
    required this.statusGreenTint,
    required this.statusAmber,
    required this.statusRed,
    required this.statusRedTint,
    required this.statusRedBorder,
    required this.statusRedTop,
    required this.statusRedBot,
    required this.statusRedLip,
    required this.cardLipShadow,
    required this.cardAmbientShadow,
  });

  bool get isDark => brightness == Brightness.dark;

  static const OrcThemeTokens dark = OrcThemeTokens(
    brightness: Brightness.dark,
    scaffoldBg: Color(0xFF141713),
    appBarBg: Color(0xFF191D17),
    railBg: Color(0xFF171B15),
    cardTop: Color(0xFF22281F),
    cardBottom: Color(0xFF1D221B),
    cardInTop: Color(0xFF262C22),
    cardInBottom: Color(0xFF1F241C),
    cardOutTop: Color(0xFF222A20),
    cardOutBottom: Color(0xFF1C221B),
    wellBg: Color(0xFF10130F),
    wellDeepBg: Color(0xFF0B0D0A),
    borderSubtle: Color(0xFF2B3227),
    borderStrong: Color(0xFF3C4637),
    bevelHighlight: Color(0x12FFFFFF),
    bevelHighlightStrong: Color(0x24FFFFFF),
    textPrimary: Color(0xFFEEF1EA),
    textSecondary: Color(0xFFA4AE9D),
    textMuted: Color(0xFF76806F),
    oliveTop: Color(0xFF64764E),
    oliveMid: Color(0xFF4E5E3C),
    oliveBot: Color(0xFF3C492D),
    oliveLip: Color(0xFF222A19),
    oliveTint: Color(0x29768761),
    oliveBorder: Color(0xFF6F8258),
    oliveText: Color(0xFFDCE6CF),
    oliveOn: Color(0xFFF4F7F0),
    amberTop: Color(0xFFF7B138),
    amberMid: Color(0xFFE08D14),
    amberBot: Color(0xFFBD6D05),
    amberLip: Color(0xFF6E3C00),
    amberTint: Color(0x1FF5A623),
    amberBorder: Color(0x6BF5A623),
    amberText: Color(0xFFFFC55C),
    amberOn: Color(0xFF171104),
    steelTop: Color(0xFF343C30),
    steelBot: Color(0xFF242A21),
    steelLip: Color(0xFF11140F),
    steelBorder: Color(0xFF444F3F),
    statusGreen: Color(0xFF4ADE80),
    statusGreenTint: Color(0x1F4ADE80),
    statusAmber: Color(0xFFF5A623),
    statusRed: Color(0xFFF87171),
    statusRedTint: Color(0x1FE55353),
    statusRedBorder: Color(0x6BE55353),
    statusRedTop: Color(0xFFD14848),
    statusRedBot: Color(0xFFA12C2C),
    statusRedLip: Color(0xFF591616),
    cardLipShadow: Color(0x73000000),
    cardAmbientShadow: Color(0x47000000),
  );

  static const OrcThemeTokens light = OrcThemeTokens(
    brightness: Brightness.light,
    scaffoldBg: Color(0xFFE0ECD9),
    appBarBg: Color(0xFFE8F2E2),
    railBg: Color(0xFFE4EFE0),
    cardTop: Color(0xFFEEF6E8),
    cardBottom: Color(0xFFE5F0DE),
    cardInTop: Color(0xFFF3F6E9),
    cardInBottom: Color(0xFFEAEFE0),
    cardOutTop: Color(0xFFECF6E4),
    cardOutBottom: Color(0xFFE1EED8),
    wellBg: Color(0xFFD5E4CC),
    wellDeepBg: Color(0xFFC9DABF),
    borderSubtle: Color(0xFFBACAB0),
    borderStrong: Color(0xFF9FB394),
    bevelHighlight: Color(0xB3FFFFFF),
    bevelHighlightStrong: Color(0xD9FFFFFF),
    textPrimary: Color(0xFF1A2216),
    textSecondary: Color(0xFF44523D),
    textMuted: Color(0xFF64755C),
    oliveTop: Color(0xFFB5CE9C),
    oliveMid: Color(0xFF9EB983),
    oliveBot: Color(0xFF88A46B),
    oliveLip: Color(0xFF637C4A),
    oliveTint: Color(0x2E88A46B),
    oliveBorder: Color(0xFF7B9660),
    oliveText: Color(0xFF2D3D20),
    oliveOn: Color(0xFF1A2413),
    amberTop: Color(0xFFFFD37A),
    amberMid: Color(0xFFF9BD4F),
    amberBot: Color(0xFFE7A22A),
    amberLip: Color(0xFFB8780A),
    amberTint: Color(0x29F5A623),
    amberBorder: Color(0x80C97B08),
    amberText: Color(0xFF7A4F00),
    amberOn: Color(0xFF241704),
    steelTop: Color(0xFFEDF5E7),
    steelBot: Color(0xFFDCE8D4),
    steelLip: Color(0xFFACC0A1),
    steelBorder: Color(0xFFB1C4A6),
    statusGreen: Color(0xFF16A34A),
    statusGreenTint: Color(0x1C16A34A),
    statusAmber: Color(0xFF9A6000),
    statusRed: Color(0xFFDC2626),
    statusRedTint: Color(0x17DC2626),
    statusRedBorder: Color(0x59DC2626),
    statusRedTop: Color(0xFFE55C5C),
    statusRedBot: Color(0xFFC93B3B),
    statusRedLip: Color(0xFF8A2222),
    cardLipShadow: Color(0x24465240),
    cardAmbientShadow: Color(0x101E281A),
  );

  @override
  OrcThemeTokens copyWith({
    Brightness? brightness,
    Color? scaffoldBg,
    Color? appBarBg,
    Color? railBg,
    Color? cardTop,
    Color? cardBottom,
    Color? cardInTop,
    Color? cardInBottom,
    Color? cardOutTop,
    Color? cardOutBottom,
    Color? wellBg,
    Color? wellDeepBg,
    Color? borderSubtle,
    Color? borderStrong,
    Color? bevelHighlight,
    Color? bevelHighlightStrong,
    Color? textPrimary,
    Color? textSecondary,
    Color? textMuted,
    Color? oliveTop,
    Color? oliveMid,
    Color? oliveBot,
    Color? oliveLip,
    Color? oliveTint,
    Color? oliveBorder,
    Color? oliveText,
    Color? oliveOn,
    Color? amberTop,
    Color? amberMid,
    Color? amberBot,
    Color? amberLip,
    Color? amberTint,
    Color? amberBorder,
    Color? amberText,
    Color? amberOn,
    Color? steelTop,
    Color? steelBot,
    Color? steelLip,
    Color? steelBorder,
    Color? statusGreen,
    Color? statusGreenTint,
    Color? statusAmber,
    Color? statusRed,
    Color? statusRedTint,
    Color? statusRedBorder,
    Color? statusRedTop,
    Color? statusRedBot,
    Color? statusRedLip,
    Color? cardLipShadow,
    Color? cardAmbientShadow,
  }) {
    return OrcThemeTokens(
      brightness: brightness ?? this.brightness,
      scaffoldBg: scaffoldBg ?? this.scaffoldBg,
      appBarBg: appBarBg ?? this.appBarBg,
      railBg: railBg ?? this.railBg,
      cardTop: cardTop ?? this.cardTop,
      cardBottom: cardBottom ?? this.cardBottom,
      cardInTop: cardInTop ?? this.cardInTop,
      cardInBottom: cardInBottom ?? this.cardInBottom,
      cardOutTop: cardOutTop ?? this.cardOutTop,
      cardOutBottom: cardOutBottom ?? this.cardOutBottom,
      wellBg: wellBg ?? this.wellBg,
      wellDeepBg: wellDeepBg ?? this.wellDeepBg,
      borderSubtle: borderSubtle ?? this.borderSubtle,
      borderStrong: borderStrong ?? this.borderStrong,
      bevelHighlight: bevelHighlight ?? this.bevelHighlight,
      bevelHighlightStrong: bevelHighlightStrong ?? this.bevelHighlightStrong,
      textPrimary: textPrimary ?? this.textPrimary,
      textSecondary: textSecondary ?? this.textSecondary,
      textMuted: textMuted ?? this.textMuted,
      oliveTop: oliveTop ?? this.oliveTop,
      oliveMid: oliveMid ?? this.oliveMid,
      oliveBot: oliveBot ?? this.oliveBot,
      oliveLip: oliveLip ?? this.oliveLip,
      oliveTint: oliveTint ?? this.oliveTint,
      oliveBorder: oliveBorder ?? this.oliveBorder,
      oliveText: oliveText ?? this.oliveText,
      oliveOn: oliveOn ?? this.oliveOn,
      amberTop: amberTop ?? this.amberTop,
      amberMid: amberMid ?? this.amberMid,
      amberBot: amberBot ?? this.amberBot,
      amberLip: amberLip ?? this.amberLip,
      amberTint: amberTint ?? this.amberTint,
      amberBorder: amberBorder ?? this.amberBorder,
      amberText: amberText ?? this.amberText,
      amberOn: amberOn ?? this.amberOn,
      steelTop: steelTop ?? this.steelTop,
      steelBot: steelBot ?? this.steelBot,
      steelLip: steelLip ?? this.steelLip,
      steelBorder: steelBorder ?? this.steelBorder,
      statusGreen: statusGreen ?? this.statusGreen,
      statusGreenTint: statusGreenTint ?? this.statusGreenTint,
      statusAmber: statusAmber ?? this.statusAmber,
      statusRed: statusRed ?? this.statusRed,
      statusRedTint: statusRedTint ?? this.statusRedTint,
      statusRedBorder: statusRedBorder ?? this.statusRedBorder,
      statusRedTop: statusRedTop ?? this.statusRedTop,
      statusRedBot: statusRedBot ?? this.statusRedBot,
      statusRedLip: statusRedLip ?? this.statusRedLip,
      cardLipShadow: cardLipShadow ?? this.cardLipShadow,
      cardAmbientShadow: cardAmbientShadow ?? this.cardAmbientShadow,
    );
  }

  @override
  OrcThemeTokens lerp(ThemeExtension<OrcThemeTokens>? other, double t) {
    if (other is! OrcThemeTokens) return this;
    Color c(Color a, Color b) => Color.lerp(a, b, t) ?? a;
    return OrcThemeTokens(
      brightness: t < 0.5 ? brightness : other.brightness,
      scaffoldBg: c(scaffoldBg, other.scaffoldBg),
      appBarBg: c(appBarBg, other.appBarBg),
      railBg: c(railBg, other.railBg),
      cardTop: c(cardTop, other.cardTop),
      cardBottom: c(cardBottom, other.cardBottom),
      cardInTop: c(cardInTop, other.cardInTop),
      cardInBottom: c(cardInBottom, other.cardInBottom),
      cardOutTop: c(cardOutTop, other.cardOutTop),
      cardOutBottom: c(cardOutBottom, other.cardOutBottom),
      wellBg: c(wellBg, other.wellBg),
      wellDeepBg: c(wellDeepBg, other.wellDeepBg),
      borderSubtle: c(borderSubtle, other.borderSubtle),
      borderStrong: c(borderStrong, other.borderStrong),
      bevelHighlight: c(bevelHighlight, other.bevelHighlight),
      bevelHighlightStrong: c(bevelHighlightStrong, other.bevelHighlightStrong),
      textPrimary: c(textPrimary, other.textPrimary),
      textSecondary: c(textSecondary, other.textSecondary),
      textMuted: c(textMuted, other.textMuted),
      oliveTop: c(oliveTop, other.oliveTop),
      oliveMid: c(oliveMid, other.oliveMid),
      oliveBot: c(oliveBot, other.oliveBot),
      oliveLip: c(oliveLip, other.oliveLip),
      oliveTint: c(oliveTint, other.oliveTint),
      oliveBorder: c(oliveBorder, other.oliveBorder),
      oliveText: c(oliveText, other.oliveText),
      oliveOn: c(oliveOn, other.oliveOn),
      amberTop: c(amberTop, other.amberTop),
      amberMid: c(amberMid, other.amberMid),
      amberBot: c(amberBot, other.amberBot),
      amberLip: c(amberLip, other.amberLip),
      amberTint: c(amberTint, other.amberTint),
      amberBorder: c(amberBorder, other.amberBorder),
      amberText: c(amberText, other.amberText),
      amberOn: c(amberOn, other.amberOn),
      steelTop: c(steelTop, other.steelTop),
      steelBot: c(steelBot, other.steelBot),
      steelLip: c(steelLip, other.steelLip),
      steelBorder: c(steelBorder, other.steelBorder),
      statusGreen: c(statusGreen, other.statusGreen),
      statusGreenTint: c(statusGreenTint, other.statusGreenTint),
      statusAmber: c(statusAmber, other.statusAmber),
      statusRed: c(statusRed, other.statusRed),
      statusRedTint: c(statusRedTint, other.statusRedTint),
      statusRedBorder: c(statusRedBorder, other.statusRedBorder),
      statusRedTop: c(statusRedTop, other.statusRedTop),
      statusRedBot: c(statusRedBot, other.statusRedBot),
      statusRedLip: c(statusRedLip, other.statusRedLip),
      cardLipShadow: c(cardLipShadow, other.cardLipShadow),
      cardAmbientShadow: c(cardAmbientShadow, other.cardAmbientShadow),
    );
  }
}

/// Tabular monospace typography helpers for paths, speeds, counts, and fingerprints.
abstract final class OrcTypography {
  static TextStyle mono({
    double fontSize = 12,
    FontWeight fontWeight = FontWeight.w500,
    Color? color,
    double? height,
  }) {
    return TextStyle(
      fontFamily: 'monospace',
      fontFamilyFallback: const [
        'JetBrains Mono',
        'Ubuntu Mono',
        'SFMono-Regular',
        'Menlo',
      ],
      fontSize: fontSize,
      fontWeight: fontWeight,
      color: color,
      height: height,
      fontFeatures: const [FontFeature.tabularFigures()],
    );
  }
}

/// Builds ORCSync Tactile v3 [ThemeData] for Dark (default) and Light modes.
abstract final class OrcTheme {
  static ThemeData dark() => _build(OrcThemeTokens.dark);
  static ThemeData light() => _build(OrcThemeTokens.light);

  static ThemeData _build(OrcThemeTokens t) {
    final isDark = t.isDark;
    final colorScheme = ColorScheme(
      brightness: t.brightness,
      primary: isDark ? t.amberMid : t.amberText,
      onPrimary: isDark ? t.amberOn : const Color(0xFFFFFAF0),
      primaryContainer: isDark ? const Color(0xFF3E2908) : const Color(0xFFFDE4B3),
      onPrimaryContainer: t.amberText,
      secondary: t.oliveMid,
      onSecondary: t.oliveOn,
      secondaryContainer: isDark ? const Color(0xFF2B3521) : const Color(0xFFD6E4CA),
      onSecondaryContainer: t.oliveText,
      tertiary: t.statusGreen,
      onTertiary: const Color(0xFF072110),
      error: t.statusRed,
      onError: const Color(0xFFFFF5F5),
      errorContainer: isDark ? const Color(0xFF421717) : const Color(0xFFFCE4E4),
      onErrorContainer: t.statusRed,
      surface: t.cardBottom,
      onSurface: t.textPrimary,
      surfaceContainerLowest: t.wellDeepBg,
      surfaceContainerLow: t.scaffoldBg,
      surfaceContainer: t.cardBottom,
      surfaceContainerHigh: t.cardTop,
      surfaceContainerHighest: t.wellBg,
      onSurfaceVariant: t.textSecondary,
      outline: t.borderStrong,
      outlineVariant: t.borderSubtle,
      shadow: Colors.black,
      scrim: Colors.black,
      inverseSurface: isDark ? const Color(0xFFEEF1EA) : const Color(0xFF1D221B),
      onInverseSurface: isDark ? const Color(0xFF1A1F17) : const Color(0xFFEEF1EA),
      inversePrimary: t.amberTop,
    );

    final base = ThemeData(
      useMaterial3: true,
      brightness: t.brightness,
      colorScheme: colorScheme,
      scaffoldBackgroundColor: t.scaffoldBg,
      extensions: [t],
    );

    return base.copyWith(
      appBarTheme: AppBarTheme(
        backgroundColor: t.appBarBg,
        foregroundColor: t.textPrimary,
        surfaceTintColor: Colors.transparent,
        elevation: 0,
        scrolledUnderElevation: 0,
        shape: Border(bottom: BorderSide(color: t.borderSubtle, width: 1)),
      ),
      cardTheme: CardThemeData(
        color: t.cardBottom,
        surfaceTintColor: Colors.transparent,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: const BorderRadius.all(Radius.circular(12)),
          side: BorderSide(color: t.borderSubtle),
        ),
      ),
      dividerTheme: DividerThemeData(
        color: t.borderSubtle,
        thickness: 1,
        space: 1,
      ),
      dialogTheme: DialogThemeData(
        backgroundColor: t.cardTop,
        surfaceTintColor: Colors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(14),
          side: BorderSide(color: t.borderStrong),
        ),
      ),
      navigationBarTheme: NavigationBarThemeData(
        backgroundColor: t.appBarBg,
        surfaceTintColor: Colors.transparent,
        indicatorColor: t.oliveTint,
        elevation: 0,
        labelTextStyle: WidgetStateProperty.resolveWith((states) {
          final selected = states.contains(WidgetState.selected);
          return TextStyle(
            fontSize: 12,
            fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
            color: selected ? t.oliveText : t.textSecondary,
          );
        }),
        iconTheme: WidgetStateProperty.resolveWith((states) {
          final selected = states.contains(WidgetState.selected);
          return IconThemeData(
            color: selected ? t.oliveText : t.textSecondary,
            size: 22,
          );
        }),
      ),
      navigationRailTheme: NavigationRailThemeData(
        backgroundColor: t.railBg,
        indicatorColor: t.oliveTint,
        selectedLabelTextStyle: TextStyle(
          fontSize: 12,
          fontWeight: FontWeight.w700,
          color: t.oliveText,
        ),
        unselectedLabelTextStyle: TextStyle(
          fontSize: 12,
          fontWeight: FontWeight.w500,
          color: t.textSecondary,
        ),
        selectedIconTheme: IconThemeData(color: t.oliveText, size: 22),
        unselectedIconTheme: IconThemeData(color: t.textSecondary, size: 22),
      ),
      floatingActionButtonTheme: FloatingActionButtonThemeData(
        backgroundColor: t.amberMid,
        foregroundColor: t.amberOn,
        elevation: 2,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: BorderSide(color: t.amberLip),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: t.wellBg,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: BorderSide(color: t.borderSubtle),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: BorderSide(color: t.borderSubtle),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: BorderSide(
            color: isDark ? t.amberMid : t.amberText,
            width: 1.5,
          ),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(
          foregroundColor: t.amberText,
        ),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: OutlinedButton.styleFrom(
          foregroundColor: t.amberText,
          side: BorderSide(color: t.borderStrong),
        ),
      ),
      snackBarTheme: SnackBarThemeData(
        backgroundColor: t.cardTop,
        contentTextStyle: TextStyle(color: t.textPrimary),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(10),
          side: BorderSide(color: t.borderStrong),
        ),
      ),
      listTileTheme: ListTileThemeData(
        iconColor: t.textSecondary,
        textColor: t.textPrimary,
      ),
      chipTheme: base.chipTheme.copyWith(
        showCheckmark: false,
        backgroundColor: t.wellBg,
        selectedColor: isDark ? t.oliveMid : t.oliveTop,
        checkmarkColor: t.oliveOn,
        iconTheme: IconThemeData(color: t.textSecondary, size: 16),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(9)),
        side: WidgetStateBorderSide.resolveWith((states) {
          final selected = states.contains(WidgetState.selected);
          return BorderSide(
            color: selected
                ? (isDark ? t.oliveBorder : t.oliveLip)
                : t.borderSubtle,
            width: selected ? 2.0 : 1.0,
          );
        }),
        // RawChip resolves WidgetStateColor on labelStyle.color (NOT WidgetStateTextStyle).
        labelStyle: TextStyle(
          color: WidgetStateColor.resolveWith((states) {
            if (states.contains(WidgetState.disabled)) {
              return t.textMuted;
            }
            return states.contains(WidgetState.selected)
                ? t.oliveOn
                : t.textPrimary;
          }),
          fontSize: 12.5,
          fontWeight: FontWeight.w600,
        ),
      ),
      segmentedButtonTheme: SegmentedButtonThemeData(
        style: ButtonStyle(
          backgroundColor: WidgetStateProperty.resolveWith((states) {
            if (states.contains(WidgetState.selected)) {
              return isDark ? t.oliveMid : t.oliveTop;
            }
            return t.wellBg;
          }),
          foregroundColor: WidgetStateProperty.resolveWith((states) {
            if (states.contains(WidgetState.selected)) {
              return t.oliveOn;
            }
            return t.textPrimary;
          }),
          side: WidgetStateProperty.resolveWith((states) {
            if (states.contains(WidgetState.selected)) {
              return BorderSide(
                color: isDark ? t.oliveBorder : t.oliveLip,
                width: 1.5,
              );
            }
            return BorderSide(color: t.borderStrong, width: 1.0);
          }),
          textStyle: WidgetStateProperty.resolveWith((states) {
            final selected = states.contains(WidgetState.selected);
            return TextStyle(
              fontSize: 12.5,
              fontWeight: selected ? FontWeight.w700 : FontWeight.w500,
            );
          }),
        ),
      ),
    );
  }
}

extension OrcThemeContext on BuildContext {
  OrcThemeTokens get orc {
    final ext = Theme.of(this).extension<OrcThemeTokens>();
    if (ext != null) return ext;
    return Theme.of(this).brightness == Brightness.light
        ? OrcThemeTokens.light
        : OrcThemeTokens.dark;
  }
}
