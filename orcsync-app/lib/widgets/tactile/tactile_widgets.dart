import 'package:material_ui/material_ui.dart';

import '../../theme/orcsync_theme.dart';

/// Visual tone for [OrcCard], corresponding to neutral, directional, or alert states.
enum OrcCardTone {
  neutral,
  incoming,
  outgoing,
  attention,
  error,
}

/// Beveled tactile card container matching `orcsync-tactile-v3.html`.
class OrcCard extends StatefulWidget {
  final Widget child;
  final OrcCardTone tone;
  final EdgeInsetsGeometry padding;
  final EdgeInsetsGeometry? margin;
  final VoidCallback? onTap;
  final BorderRadiusGeometry borderRadius;

  const OrcCard({
    super.key,
    required this.child,
    this.tone = OrcCardTone.neutral,
    this.padding = const EdgeInsets.all(14),
    this.margin,
    this.onTap,
    this.borderRadius = const BorderRadius.all(Radius.circular(12)),
  });

  @override
  State<OrcCard> createState() => _OrcCardState();
}

class _OrcCardState extends State<OrcCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final (top, bottom, baseBorder, hoverBorder) = switch (widget.tone) {
      OrcCardTone.neutral => (
          t.cardTop,
          t.cardBottom,
          t.borderSubtle,
          t.borderStrong,
        ),
      OrcCardTone.incoming => (
          t.cardInTop,
          t.cardInBottom,
          t.borderSubtle,
          t.amberBorder,
        ),
      OrcCardTone.outgoing => (
          t.cardOutTop,
          t.cardOutBottom,
          t.borderSubtle,
          t.oliveBorder,
        ),
      OrcCardTone.attention => (
          t.cardInTop,
          t.cardInBottom,
          t.amberBorder,
          t.amberText,
        ),
      OrcCardTone.error => (
          t.cardTop,
          t.cardBottom,
          t.statusRedBorder,
          t.statusRed,
        ),
    };

    final border = (widget.onTap != null && _hovered) ? hoverBorder : baseBorder;
    final radius = widget.borderRadius.resolve(Directionality.of(context));

    Widget surface = AnimatedContainer(
      duration: const Duration(milliseconds: 120),
      decoration: BoxDecoration(
        borderRadius: radius,
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [top, bottom],
        ),
        border: Border.all(color: border, width: 1),
        boxShadow: [
          BoxShadow(
            color: t.cardLipShadow,
            offset: const Offset(0, 2),
            blurRadius: 0,
          ),
          BoxShadow(
            color: t.cardAmbientShadow,
            offset: const Offset(0, 5),
            blurRadius: 12,
          ),
        ],
      ),
      child: ClipRRect(
        borderRadius: radius,
        child: Stack(
          children: [
            // Subtle 1px top highlight bevel
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              child: Container(height: 1, color: t.bevelHighlight),
            ),
            // Always provide a transparent Material above the opaque card
            // background so descendant InkWells (e.g. accordion headers,
            // contract rows, icon buttons) paint hover & splash highlights
            // on top of the card instead of behind it.
            Material(
              type: MaterialType.transparency,
              child: widget.onTap != null
                  ? InkWell(
                      onTap: widget.onTap,
                      onHover: (hovered) {
                        if (_hovered != hovered) {
                          setState(() => _hovered = hovered);
                        }
                      },
                      borderRadius: radius,
                      child: Padding(
                        padding: widget.padding,
                        child: widget.child,
                      ),
                    )
                  : Padding(
                      padding: widget.padding,
                      child: widget.child,
                    ),
            ),
          ],
        ),
      ),
    );

    if (widget.margin != null) {
      surface = Padding(padding: widget.margin!, child: surface);
    }
    return surface;
  }
}

/// Recessed monospace/path well (`borderRadius: 8`, darker inset surface).
class OrcWell extends StatelessWidget {
  final Widget child;
  final EdgeInsetsGeometry padding;
  final bool deep;
  final VoidCallback? onTap;

  const OrcWell({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.symmetric(horizontal: 10, vertical: 7),
    this.deep = false,
    this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final radius = BorderRadius.circular(8);
    final inner = Container(
      decoration: BoxDecoration(
        color: deep ? t.wellDeepBg : t.wellBg,
        borderRadius: radius,
        border: Border.all(color: t.borderSubtle, width: 1),
      ),
      child: ClipRRect(
        borderRadius: radius,
        child: Stack(
          children: [
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              child: Container(
                height: 2,
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [
                      Colors.black.withValues(alpha: t.isDark ? 0.42 : 0.12),
                      Colors.transparent,
                    ],
                  ),
                ),
              ),
            ),
            if (onTap != null)
              Material(
                type: MaterialType.transparency,
                child: InkWell(
                  onTap: onTap,
                  borderRadius: radius,
                  child: Padding(padding: padding, child: child),
                ),
              )
            else
              Padding(padding: padding, child: child),
          ],
        ),
      ),
    );
    return inner;
  }
}

enum OrcButtonVariant { primary, olive, steel, outline, danger }

enum OrcButtonSize { md, sm, xs }

/// Beveled hardware-inspired button with 1.5px press depression and >=48dp touch target.
class OrcButton extends StatefulWidget {
  final String label;
  final IconData? icon;
  final VoidCallback? onPressed;
  final OrcButtonVariant variant;
  final OrcButtonSize size;
  final bool loading;
  final bool expand;

  const OrcButton({
    super.key,
    required this.label,
    this.icon,
    required this.onPressed,
    this.variant = OrcButtonVariant.steel,
    this.size = OrcButtonSize.sm,
    this.loading = false,
    this.expand = false,
  });

  @override
  State<OrcButton> createState() => _OrcButtonState();
}

class _OrcButtonState extends State<OrcButton> {
  bool _pressed = false;
  bool _hovered = false;

  bool get _enabled => widget.onPressed != null && !widget.loading;

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final (
      EdgeInsets visualPadding,
      double fontSize,
      double iconSize,
      double radius,
    ) = switch (widget.size) {
      OrcButtonSize.md => (
          const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          13.0,
          16.0,
          9.0,
        ),
      OrcButtonSize.sm => (
          const EdgeInsets.symmetric(horizontal: 11, vertical: 7.5),
          12.0,
          14.0,
          8.0,
        ),
      OrcButtonSize.xs => (
          const EdgeInsets.symmetric(horizontal: 9, vertical: 5.5),
          11.5,
          13.0,
          7.0,
        ),
    };

    final (
      Color fg,
      List<Color>? gradient,
      Color borderColor,
      Color? lipColor,
      Color? topBevel,
    ) = switch (widget.variant) {
      OrcButtonVariant.primary => (
          t.amberOn,
          [t.amberTop, t.amberMid, t.amberBot],
          t.amberLip,
          t.amberLip,
          const Color(0x8CFFF5D7),
        ),
      OrcButtonVariant.olive => (
          t.oliveOn,
          [t.oliveTop, t.oliveMid, t.oliveBot],
          t.oliveLip,
          t.oliveLip,
          const Color(0x47E6F5D2),
        ),
      OrcButtonVariant.steel => (
          t.textPrimary,
          [t.steelTop, t.steelBot],
          t.steelBorder,
          t.steelLip,
          t.bevelHighlightStrong,
        ),
      OrcButtonVariant.outline => (
          t.textPrimary,
          null,
          t.borderStrong,
          null,
          null,
        ),
      OrcButtonVariant.danger => (
          const Color(0xFFFFF5F5),
          [t.statusRedTop, t.statusRedBot],
          t.statusRedLip,
          t.statusRedLip,
          const Color(0x4DFFDCDC),
        ),
    };

    final isDown = _pressed && _enabled;
    final isHovered = _hovered && _enabled && !isDown;

    final content = Row(
      mainAxisSize: widget.expand ? MainAxisSize.max : MainAxisSize.min,
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        if (widget.loading) ...[
          SizedBox(
            width: iconSize,
            height: iconSize,
            child: CircularProgressIndicator(
              strokeWidth: 2,
              valueColor: AlwaysStoppedAnimation<Color>(fg),
            ),
          ),
          const SizedBox(width: 6),
        ] else if (widget.icon != null) ...[
          Icon(widget.icon, size: iconSize, color: fg),
          const SizedBox(width: 6),
        ],
        Flexible(
          child: Text(
            widget.label,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: TextStyle(
              color: fg,
              fontSize: fontSize,
              fontWeight: FontWeight.w600,
              height: 1.1,
            ),
          ),
        ),
      ],
    );

    final visualButton = AnimatedContainer(
      duration: const Duration(milliseconds: 60),
      transform: Matrix4.translationValues(0, isDown ? 1.5 : 0, 0),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(radius),
        gradient: gradient != null
            ? LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: gradient,
              )
            : null,
        color: gradient == null ? Colors.transparent : null,
        border: Border.all(
          color: borderColor,
          width: widget.variant == OrcButtonVariant.outline ? 1.5 : 1,
        ),
        boxShadow: lipColor == null
            ? null
            : [
                BoxShadow(
                  color: lipColor,
                  offset: Offset(0, isDown ? 0.5 : 2),
                  blurRadius: 0,
                ),
              ],
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(radius),
        child: Stack(
          children: [
            if (topBevel != null && !isDown)
              Positioned(
                top: 0,
                left: 0,
                right: 0,
                child: Container(height: 1, color: topBevel),
              ),
            if (isHovered)
              Positioned.fill(
                child: IgnorePointer(
                  child: ColoredBox(
                    color: Colors.white.withValues(
                      alpha: t.isDark ? 0.08 : 0.16,
                    ),
                  ),
                ),
              ),
            Padding(padding: visualPadding, child: content),
          ],
        ),
      ),
    );

    // Ensure >=48dp interactive hit target while preserving crisp compact button height.
    return Semantics(
      button: true,
      enabled: _enabled,
      label: widget.label,
      child: MouseRegion(
        cursor: _enabled ? SystemMouseCursors.click : SystemMouseCursors.basic,
        onEnter: (_) {
          if (!_hovered) setState(() => _hovered = true);
        },
        onExit: (_) {
          if (_hovered) setState(() => _hovered = false);
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: _enabled ? (_) => setState(() => _pressed = true) : null,
          onTapCancel: _enabled ? () => setState(() => _pressed = false) : null,
          onTapUp: _enabled ? (_) => setState(() => _pressed = false) : null,
          onTap: _enabled ? widget.onPressed : null,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
            child: Center(
              widthFactor: widget.expand ? null : 1.0,
              heightFactor: 1.0,
              child: Opacity(
                opacity: _enabled ? 1.0 : 0.48,
                child: visualButton,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Compact tactile steel icon button (34dp visual frame, 48dp accessible hit area).
class OrcIconButton extends StatelessWidget {
  final IconData icon;
  final String tooltip;
  final VoidCallback? onPressed;
  final Color? iconColor;

  const OrcIconButton({
    super.key,
    required this.icon,
    required this.tooltip,
    required this.onPressed,
    this.iconColor,
  });

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final enabled = onPressed != null;
    return Tooltip(
      message: tooltip,
      child: Semantics(
        button: true,
        enabled: enabled,
        label: tooltip,
        child: InkWell(
          onTap: onPressed,
          borderRadius: BorderRadius.circular(10),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
            child: Center(
              widthFactor: 1.0,
              heightFactor: 1.0,
              child: Opacity(
                opacity: enabled ? 1.0 : 0.45,
                child: Container(
                  width: 34,
                  height: 34,
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(8),
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [t.steelTop, t.steelBot],
                    ),
                    border: Border.all(color: t.borderSubtle),
                    boxShadow: [
                      BoxShadow(
                        color: t.steelLip,
                        offset: const Offset(0, 1.5),
                        blurRadius: 0,
                      ),
                    ],
                  ),
                  child: Icon(
                    icon,
                    size: 18,
                    color: iconColor ?? t.textSecondary,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

enum OrcLedColor { green, amber, red, muted }

/// Hardware-style 9dp status LED with specular highlight and subtle glow.
class OrcStatusLed extends StatelessWidget {
  final OrcLedColor color;
  final double size;

  const OrcStatusLed({
    super.key,
    required this.color,
    this.size = 9,
  });

  @override
  Widget build(BuildContext context) {
    final (center, edge, glow) = switch (color) {
      OrcLedColor.green => (
          const Color(0xFF86EFAC),
          const Color(0xFF16A34A),
          const Color(0x734ADE80),
        ),
      OrcLedColor.amber => (
          const Color(0xFFFDE68A),
          const Color(0xFFD97706),
          const Color(0x73F5A623),
        ),
      OrcLedColor.red => (
          const Color(0xFFFCA5A5),
          const Color(0xFFDC2626),
          const Color(0x73DC2626),
        ),
      OrcLedColor.muted => (
          const Color(0xFF6B7280),
          const Color(0xFF374151),
          Colors.transparent,
        ),
    };

    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        gradient: RadialGradient(
          center: const Alignment(-0.3, -0.3),
          colors: [center, edge],
        ),
        border: Border.all(
          color: Colors.black.withValues(alpha: 0.45),
          width: 1,
        ),
        boxShadow: glow == Colors.transparent
            ? null
            : [BoxShadow(color: glow, blurRadius: 6, spreadRadius: 0.5)],
      ),
      child: Align(
        alignment: const Alignment(-0.45, -0.45),
        child: Container(
          width: size * 0.28,
          height: size * 0.28,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: Colors.white.withValues(alpha: 0.75),
          ),
        ),
      ),
    );
  }
}

enum OrcPillTone { green, amber, olive, red, muted }

/// Compact bordered tactile status / direction chip.
class OrcPill extends StatelessWidget {
  final String label;
  final OrcPillTone tone;
  final IconData? icon;
  final OrcLedColor? led;
  final bool mono;

  const OrcPill({
    super.key,
    required this.label,
    this.tone = OrcPillTone.muted,
    this.icon,
    this.led,
    this.mono = false,
  });

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final (bg, border, fg) = switch (tone) {
      OrcPillTone.green => (
          t.statusGreenTint,
          t.statusGreen.withValues(alpha: 0.34),
          t.statusGreen,
        ),
      OrcPillTone.amber => (t.amberTint, t.amberBorder, t.amberText),
      OrcPillTone.olive => (t.oliveTint, t.oliveBorder, t.oliveText),
      OrcPillTone.red => (t.statusRedTint, t.statusRedBorder, t.statusRed),
      OrcPillTone.muted => (t.wellBg, t.borderSubtle, t.textSecondary),
    };

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
      decoration: BoxDecoration(
        color: bg,
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: border, width: 1),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (led != null) ...[
            OrcStatusLed(color: led!, size: 7.5),
            const SizedBox(width: 5),
          ] else if (icon != null) ...[
            Icon(icon, size: 12.5, color: fg),
            const SizedBox(width: 4),
          ],
          Flexible(
            child: Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: mono
                  ? OrcTypography.mono(
                      fontSize: 11,
                      fontWeight: FontWeight.w600,
                      color: fg,
                    )
                  : TextStyle(
                      fontSize: 11,
                      fontWeight: FontWeight.w600,
                      color: fg,
                      height: 1.15,
                    ),
            ),
          ),
        ],
      ),
    );
  }
}

class OrcSegmentOption<T> {
  final T value;
  final String label;
  final Key? key;

  const OrcSegmentOption({
    required this.value,
    required this.label,
    this.key,
  });
}

/// Recessed segmented control with beveled Armor Olive selected pill.
class OrcSegmentedControl<T> extends StatelessWidget {
  final List<OrcSegmentOption<T>> options;
  final T selected;
  final ValueChanged<T> onChanged;
  final bool expand;

  const OrcSegmentedControl({
    super.key,
    required this.options,
    required this.selected,
    required this.onChanged,
    this.expand = false,
  });

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final items = options.map((opt) {
      final active = opt.value == selected;
      final child = MouseRegion(
        cursor: SystemMouseCursors.click,
        child: GestureDetector(
          key: opt.key,
          behavior: HitTestBehavior.opaque,
          onTap: () => onChanged(opt.value),
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 38),
            child: AnimatedContainer(
              duration: const Duration(milliseconds: 120),
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 7),
              alignment: Alignment.center,
              decoration: active
                  ? BoxDecoration(
                      borderRadius: BorderRadius.circular(7),
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [t.oliveTop, t.oliveBot],
                      ),
                      border: Border.all(color: t.oliveLip),
                      boxShadow: [
                        BoxShadow(
                          color: t.oliveLip,
                          offset: const Offset(0, 1.5),
                          blurRadius: 0,
                        ),
                      ],
                    )
                  : BoxDecoration(
                      borderRadius: BorderRadius.circular(7),
                    ),
              child: Text(
                opt.label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w600,
                  color: active ? t.oliveOn : t.textSecondary,
                ),
              ),
            ),
          ),
        ),
      );
      return expand ? Expanded(child: child) : child;
    }).toList(growable: false);

    return Container(
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: t.wellBg,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: t.borderSubtle),
      ),
      child: Row(
        mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
        children: items,
      ),
    );
  }
}

/// Hardware-inspired toggle switch with recessed track and metallic/amber thumb.
class OrcSwitch extends StatelessWidget {
  final bool value;
  final ValueChanged<bool>? onChanged;
  final String? semanticLabel;

  const OrcSwitch({
    super.key,
    required this.value,
    required this.onChanged,
    this.semanticLabel,
  });

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final enabled = onChanged != null;
    return Semantics(
      toggled: value,
      enabled: enabled,
      label: semanticLabel,
      child: MouseRegion(
        cursor: enabled ? SystemMouseCursors.click : SystemMouseCursors.basic,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: enabled ? () => onChanged!(!value) : null,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
            child: Center(
              widthFactor: 1.0,
              heightFactor: 1.0,
              child: Opacity(
                opacity: enabled ? 1.0 : 0.45,
                child: AnimatedContainer(
                  duration: const Duration(milliseconds: 160),
                  width: 44,
                  height: 25,
                  padding: const EdgeInsets.all(2),
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(13),
                    gradient: value
                        ? LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            colors: [t.oliveBot, t.oliveTop],
                          )
                        : null,
                    color: value ? null : t.wellBg,
                    border: Border.all(
                      color: value ? t.oliveBorder : t.borderStrong,
                      width: 1,
                    ),
                  ),
                  child: AnimatedAlign(
                    duration: const Duration(milliseconds: 160),
                    curve: Curves.easeOutCubic,
                    alignment:
                        value ? Alignment.centerRight : Alignment.centerLeft,
                    child: Container(
                      width: 19,
                      height: 19,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        gradient: LinearGradient(
                          begin: Alignment.topCenter,
                          end: Alignment.bottomCenter,
                          colors: value
                              ? const [Color(0xFFFFF5DC), Color(0xFFF5B23E)]
                              : const [Color(0xFFE5E8E1), Color(0xFFB5BDB0)],
                        ),
                        border: Border.all(
                          color: Colors.black.withValues(alpha: 0.35),
                          width: 1,
                        ),
                        boxShadow: [
                          BoxShadow(
                            color: Colors.black.withValues(alpha: 0.3),
                            offset: const Offset(0, 1.5),
                            blurRadius: 2.5,
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Recessed deep track with beveled Forged Amber progress bar.
class OrcProgressBar extends StatelessWidget {
  final double? value;
  final double height;

  const OrcProgressBar({
    super.key,
    required this.value,
    this.height = 9,
  });

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    final clamped = value?.clamp(0.0, 1.0);
    return Container(
      height: height,
      decoration: BoxDecoration(
        color: t.wellDeepBg,
        borderRadius: BorderRadius.circular(height / 2),
        border: Border.all(color: t.borderSubtle, width: 1),
      ),
      child: ClipRRect(
        borderRadius: BorderRadius.circular(height / 2),
        child: clamped == null
            ? LinearProgressIndicator(
                backgroundColor: Colors.transparent,
                valueColor: AlwaysStoppedAnimation<Color>(t.amberMid),
                minHeight: height,
              )
            : FractionallySizedBox(
                alignment: Alignment.centerLeft,
                widthFactor: clamped,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(height / 2),
                    gradient: const LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [
                        Color(0xFFFFCB66),
                        Color(0xFFE58E12),
                        Color(0xFFB36200),
                      ],
                    ),
                  ),
                ),
              ),
      ),
    );
  }
}

/// Subtle directional orientation strip for Sync Feed and Folders tabs.
class OrcDirectionLegend extends StatelessWidget {
  final String leftLabel;
  final String rightLabel;

  const OrcDirectionLegend({
    super.key,
    required this.leftLabel,
    required this.rightLabel,
  });

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 2, vertical: 2),
      child: Row(
        children: [
          Flexible(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.arrow_back, size: 12, color: t.amberText),
                const SizedBox(width: 4),
                Flexible(
                  child: Text(
                    leftLabel,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: 11.5,
                      fontWeight: FontWeight.w600,
                      color: t.amberText,
                    ),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: 12),
          Flexible(
            child: Row(
              mainAxisSize: MainAxisSize.min,
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                Flexible(
                  child: Text(
                    rightLabel,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    textAlign: TextAlign.end,
                    style: TextStyle(
                      fontSize: 11.5,
                      fontWeight: FontWeight.w600,
                      color: t.oliveText,
                    ),
                  ),
                ),
                const SizedBox(width: 4),
                Icon(Icons.arrow_forward, size: 12, color: t.oliveText),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// Chronological day divider pill (`Today`, `Yesterday`, `Nov 29`).
class OrcDayDivider extends StatelessWidget {
  final String label;

  const OrcDayDivider({super.key, required this.label});

  @override
  Widget build(BuildContext context) {
    final t = context.orc;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: Row(
        children: [
          Expanded(child: Container(height: 1, color: t.borderSubtle)),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 10),
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 3),
              decoration: BoxDecoration(
                color: t.wellBg,
                borderRadius: BorderRadius.circular(999),
                border: Border.all(color: t.borderSubtle),
              ),
              child: Text(
                label,
                style: TextStyle(
                  fontSize: 11,
                  fontWeight: FontWeight.w600,
                  color: t.textMuted,
                ),
              ),
            ),
          ),
          Expanded(child: Container(height: 1, color: t.borderSubtle)),
        ],
      ),
    );
  }
}
