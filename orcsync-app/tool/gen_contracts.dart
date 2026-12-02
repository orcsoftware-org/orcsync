// ignore_for_file: avoid_print

import 'dart:convert';
import 'dart:io';

/// Strict, zero-dependency code generator for Orcsync's Rust -> Dart
/// management wire protocol (ADR-0004).
///
/// Reads:
///   ../spec/contracts/management.schema.json
///   ../spec/contracts/management_golden.json (for command_response_map)
///
/// Emits:
///   lib/models/generated/wire_models.g.dart
///   lib/backend/generated/orcsync_api_client.g.dart
///
/// Pass `--check` to verify checked-in files match freshly generated output
/// without overwriting them (exits non-zero on drift).
void main(List<String> args) {
  final checkOnly = args.contains('--check');
  final appDir = Directory.current;
  final contractsDir = Directory('${appDir.parent.path}/spec/contracts');
  final schemaFile = File('${contractsDir.path}/management.schema.json');
  final goldenFile = File('${contractsDir.path}/management_golden.json');

  if (!schemaFile.existsSync() || !goldenFile.existsSync()) {
    stderr.writeln(
      'Missing contract files under ${contractsDir.path}. Run `make gen-contracts` from repo root.',
    );
    exit(1);
  }

  final schema =
      jsonDecode(schemaFile.readAsStringSync()) as Map<String, dynamic>;
  final golden =
      jsonDecode(goldenFile.readAsStringSync()) as Map<String, dynamic>;
  final defs = (schema[r'$defs'] as Map<String, dynamic>?) ??
      (throw StateError('Schema missing \$defs'));
  final cmdRespMap =
      (golden['command_response_map'] as Map<String, dynamic>?)
          ?.map((k, v) => MapEntry(k, v.toString())) ??
      (throw StateError('Golden bundle missing command_response_map'));

  final gen = _ContractGenerator(defs, cmdRespMap);
  final modelsRaw = gen.generateWireModels();
  final clientRaw = gen.generateApiClient();

  final modelsFormatted = _formatDart(modelsRaw);
  final clientFormatted = _formatDart(clientRaw);

  final modelsOut = File('${appDir.path}/lib/models/generated/wire_models.g.dart');
  final clientOut =
      File('${appDir.path}/lib/backend/generated/orcsync_api_client.g.dart');

  if (checkOnly) {
    var drifted = false;
    for (final entry in [(modelsOut, modelsFormatted), (clientOut, clientFormatted)]) {
      final file = entry.$1;
      final expected = entry.$2;
      if (!file.existsSync() || file.readAsStringSync() != expected) {
        stderr.writeln(
          'DRIFT DETECTED: ${file.path} is out of date. Run `make gen-contracts`.',
        );
        drifted = true;
      }
    }
    if (drifted) exit(1);
    print('Generated Dart contract files are up to date.');
    return;
  }

  modelsOut.parent.createSync(recursive: true);
  clientOut.parent.createSync(recursive: true);
  modelsOut.writeAsStringSync(modelsFormatted);
  clientOut.writeAsStringSync(clientFormatted);
  print('Generated:\n  ${modelsOut.path}\n  ${clientOut.path}');
}

String _formatDart(String source) {
  final tmp = Directory.systemTemp.createTempSync('orcsync_fmt_');
  try {
    final file = File('${tmp.path}/out.dart')..writeAsStringSync(source);
    final res = Process.runSync('dart', ['format', '--output=show', file.path]);
    if (res.exitCode != 0) {
      stderr.writeln('dart format failed:\n${res.stderr}');
      exit(1);
    }
    // `dart format --output=show` writes the formatted file to stdout.
    final out = res.stdout.toString();
    // Strip trailing summary line if dart format emits "Formatted ..."
    final lines = out.split('\n');
    if (lines.isNotEmpty &&
        (lines.last.isEmpty &&
            lines.length >= 2 &&
            lines[lines.length - 2].startsWith('Formatted '))) {
      return '${lines.sublist(0, lines.length - 2).join('\n')}\n';
    }
    return file.readAsStringSync();
  } finally {
    tmp.deleteSync(recursive: true);
  }
}

class _FieldSpec {
  final String wireName;
  final String dartName;
  final _TypeSpec type;
  final bool isRequired;
  final Object? schemaDefault;

  _FieldSpec({
    required this.wireName,
    required this.dartName,
    required this.type,
    required this.isRequired,
    required this.schemaDefault,
  });

  bool get hasExplicitDefault =>
      !isRequired && !type.nullable && _defaultConstExpr != null;

  String? get _defaultConstExpr {
    if (schemaDefault is bool) return schemaDefault.toString();
    if (schemaDefault is int) return schemaDefault.toString();
    if (schemaDefault is String) {
      if (type.kind == _TypeKind.ref && type.refName != null) {
        return '${type.refName!}Dto.${_safeDartIdent(_toCamelCase(schemaDefault as String))}';
      }
      return _dartStringLiteral(schemaDefault as String);
    }
    if (type.kind == _TypeKind.list) return 'const []';
    if (type.kind == _TypeKind.map) return 'const {}';
    if (type.kind == _TypeKind.boolType) return 'false';
    if (type.kind == _TypeKind.stringType) return "''";
    if (type.kind == _TypeKind.intType) return '0';
    return null;
  }

  String get defaultExpr => _defaultConstExpr!;
}

enum _TypeKind { stringType, intType, boolType, list, map, ref }

class _TypeSpec {
  final _TypeKind kind;
  final bool nullable;
  final String? refName;
  final _TypeSpec? element;

  const _TypeSpec({
    required this.kind,
    this.nullable = false,
    this.refName,
    this.element,
  });

  String dartType(Set<String> enumDefs) {
    final base = switch (kind) {
      _TypeKind.stringType => 'String',
      _TypeKind.intType => 'int',
      _TypeKind.boolType => 'bool',
      _TypeKind.list => 'List<${element!.dartType(enumDefs)}>',
      _TypeKind.map => 'Map<String, ${element!.dartType(enumDefs)}>',
      _TypeKind.ref => '${refName!}Dto',
    };
    return nullable ? '$base?' : base;
  }

  String decodeExpr(String rawExpr, Set<String> enumDefs, {String? fallbackExpr}) {
    if (nullable) {
      return switch (kind) {
        _TypeKind.stringType => '$rawExpr?.toString()',
        _TypeKind.intType => '($rawExpr as num?)?.toInt()',
        _TypeKind.boolType => '$rawExpr as bool?',
        _ => '$rawExpr == null ? null : ${_decodeNonNull(rawExpr, enumDefs)}',
      };
    }
    final inner = _decodeNonNull(rawExpr, enumDefs);
    if (fallbackExpr != null) {
      return '$rawExpr == null ? $fallbackExpr : $inner';
    }
    return inner;
  }

  String _decodeNonNull(String rawExpr, Set<String> enumDefs) {
    return switch (kind) {
      _TypeKind.stringType => '$rawExpr.toString()',
      _TypeKind.intType => '($rawExpr as num).toInt()',
      _TypeKind.boolType => '$rawExpr as bool',
      _TypeKind.list =>
        '($rawExpr as List<dynamic>).map((e) => ${element!.decodeExpr('e', enumDefs)}).toList()',
      _TypeKind.map =>
        '($rawExpr as Map<String, dynamic>).map((k, v) => MapEntry(k, ${element!.decodeExpr('v', enumDefs)}))',
      _TypeKind.ref => enumDefs.contains(refName)
          ? '${refName!}Dto.fromWire($rawExpr.toString())'
          : '${refName!}Dto.fromJson(Map<String, dynamic>.from($rawExpr as Map))',
    };
  }

  String encodeExpr(String expr, Set<String> enumDefs) {
    final nonNullExpr = nullable ? '$expr!' : expr;
    final encoded = switch (kind) {
      _TypeKind.stringType || _TypeKind.intType || _TypeKind.boolType => expr,
      _TypeKind.list =>
        '${nullable ? '$expr?' : expr}.map((e) => ${element!.encodeExpr('e', enumDefs)}).toList()',
      _TypeKind.map =>
        '${nullable ? '$expr?' : expr}.map((k, v) => MapEntry(k, ${element!.encodeExpr('v', enumDefs)}))',
      _TypeKind.ref => enumDefs.contains(refName)
          ? (nullable ? '$expr?.wireValue' : '$nonNullExpr.wireValue')
          : (nullable ? '$expr?.toJson()' : '$nonNullExpr.toJson()'),
    };
    return encoded;
  }
}

class _TaggedVariantSpec {
  final String tagKey;
  final String tagValue;
  final String className;
  final String? refTarget;
  final List<_FieldSpec> fields;

  _TaggedVariantSpec({
    required this.tagKey,
    required this.tagValue,
    required this.className,
    this.refTarget,
    required this.fields,
  });

  bool get isUnit => refTarget == null && fields.isEmpty;
  bool get isSingleItemsList =>
      refTarget == null &&
      fields.length == 1 &&
      fields.first.wireName == 'items' &&
      fields.first.type.kind == _TypeKind.list;
}

class _ContractGenerator {
  final Map<String, dynamic> defs;
  final Map<String, String> cmdRespMap;
  final Set<String> enumDefs = {};
  final Set<String> taggedUnionDefs = {};
  final Map<String, _TaggedVariantSpec> responseVariantsByStatus = {};
  final List<_TaggedVariantSpec> requestVariants = [];
  final List<_TaggedVariantSpec> responseVariants = [];

  _ContractGenerator(this.defs, this.cmdRespMap) {
    _classifyDefs();
  }

  void _classifyDefs() {
    for (final entry in defs.entries) {
      final name = entry.key;
      final def = entry.value as Map<String, dynamic>;
      if (_isStringEnum(def)) {
        enumDefs.add(name);
      } else if (def.containsKey('oneOf')) {
        taggedUnionDefs.add(name);
      } else if (def['type'] == 'object' && def.containsKey('properties')) {
        // Regular struct DTO
      } else {
        throw StateError('Unsupported \$defs construct for $name: ${def.keys}');
      }
    }

    // Pre-parse ManagementRequest and ManagementResponse variants
    final reqDef = defs['ManagementRequest'] as Map<String, dynamic>;
    for (final raw in (reqDef['oneOf'] as List<dynamic>)) {
      requestVariants.add(_parseTaggedVariant(
        raw as Map<String, dynamic>,
        tagKey: 'cmd',
        suffix: 'RequestDto',
        ctx: 'ManagementRequest',
      ));
    }
    final respDef = defs['ManagementResponse'] as Map<String, dynamic>;
    for (final raw in (respDef['oneOf'] as List<dynamic>)) {
      final v = _parseTaggedVariant(
        raw as Map<String, dynamic>,
        tagKey: 'status',
        suffix: 'ResponseDto',
        ctx: 'ManagementResponse',
      );
      responseVariants.add(v);
      responseVariantsByStatus[v.tagValue] = v;
    }
  }

  bool _isStringEnum(Map<String, dynamic> def) {
    if (def['type'] == 'string' && def['enum'] is List) return true;
    final oneOf = def['oneOf'];
    if (oneOf is List && oneOf.isNotEmpty) {
      return oneOf.every((v) =>
          v is Map<String, dynamic> &&
          v['type'] == 'string' &&
          v['const'] is String &&
          !v.containsKey('properties'));
    }
    return false;
  }

  List<String> _extractStringEnumValues(Map<String, dynamic> def) {
    if (def['enum'] is List) {
      return (def['enum'] as List).map((e) => e.toString()).toList();
    }
    return (def['oneOf'] as List)
        .map((v) => (v as Map<String, dynamic>)['const'].toString())
        .toList();
  }

  String _detectTagKey(String name, List<dynamic> variants) {
    final first = variants.first as Map<String, dynamic>;
    final props = first['properties'] as Map<String, dynamic>?;
    if (props == null) {
      throw StateError('Union $name variant missing properties');
    }
    for (final entry in props.entries) {
      final p = entry.value as Map<String, dynamic>;
      if (p['const'] is String) {
        return entry.key;
      }
    }
    throw StateError('Union $name has no const tag property');
  }

  _TaggedVariantSpec _parseTaggedVariant(
    Map<String, dynamic> raw, {
    required String tagKey,
    required String suffix,
    required String ctx,
    String? classPrefix,
  }) {
    final props = (raw['properties'] as Map<String, dynamic>?) ?? const {};
    final tagProp = props[tagKey] as Map<String, dynamic>?;
    final tagValue = tagProp?['const']?.toString();
    if (tagValue == null) {
      throw StateError('$ctx variant missing const tag "$tagKey": $raw');
    }
    final reqSet = ((raw['required'] as List?) ?? const [])
        .map((e) => e.toString())
        .toSet();

    final ref = raw[r'$ref']?.toString();
    String? refTarget;
    if (ref != null) {
      refTarget = _refName(ref, '$ctx.$tagValue');
    }

    final fields = <_FieldSpec>[];
    for (final entry in props.entries) {
      if (entry.key == tagKey) continue;
      final propMap = entry.value as Map<String, dynamic>;
      fields.add(_parseField(
        entry.key,
        propMap,
        reqSet.contains(entry.key),
        '$ctx.$tagValue.${entry.key}',
      ));
    }

    final basePascal = _toPascalCase(tagValue);
    final className =
        classPrefix != null ? '$classPrefix$basePascal$suffix' : '$basePascal$suffix';

    return _TaggedVariantSpec(
      tagKey: tagKey,
      tagValue: tagValue,
      className: className,
      refTarget: refTarget,
      fields: fields,
    );
  }

  _FieldSpec _parseField(
    String wireName,
    Map<String, dynamic> prop,
    bool isRequired,
    String ctx,
  ) {
    final type = _parseType(prop, ctx);
    return _FieldSpec(
      wireName: wireName,
      dartName: _safeDartIdent(_toCamelCase(wireName)),
      type: type,
      isRequired: isRequired,
      schemaDefault: prop['default'],
    );
  }

  _TypeSpec _parseType(Map<String, dynamic> prop, String ctx) {
    if (prop.containsKey('not') || prop.containsKey('patternProperties')) {
      throw StateError('Unsupported JSON Schema construct at $ctx: $prop');
    }
    if (prop.containsKey(r'$ref')) {
      return _TypeSpec(
        kind: _TypeKind.ref,
        refName: _refName(prop[r'$ref'].toString(), ctx),
      );
    }
    if (prop.containsKey('anyOf')) {
      final branches = prop['anyOf'] as List<dynamic>;
      if (branches.length == 2) {
        final nonNull = branches
            .cast<Map<String, dynamic>>()
            .where((b) => b['type'] != 'null')
            .toList();
        final hasNull = branches
            .cast<Map<String, dynamic>>()
            .any((b) => b['type'] == 'null');
        if (hasNull && nonNull.length == 1) {
          final inner = _parseType(nonNull.first, ctx);
          return _TypeSpec(
            kind: inner.kind,
            nullable: true,
            refName: inner.refName,
            element: inner.element,
          );
        }
      }
      throw StateError('Unsupported anyOf union at $ctx: $prop');
    }

    final rawType = prop['type'];
    String baseType;
    var nullable = false;
    if (rawType is String) {
      baseType = rawType;
    } else if (rawType is List) {
      final list = rawType.map((e) => e.toString()).toList();
      if (list.length == 2 && list.contains('null')) {
        nullable = true;
        baseType = list.firstWhere((e) => e != 'null');
      } else {
        throw StateError('Unsupported multi-type list at $ctx: $rawType');
      }
    } else {
      throw StateError('Missing or unsupported type at $ctx: $prop');
    }

    switch (baseType) {
      case 'string':
        return _TypeSpec(kind: _TypeKind.stringType, nullable: nullable);
      case 'integer':
        return _TypeSpec(kind: _TypeKind.intType, nullable: nullable);
      case 'boolean':
        return _TypeSpec(kind: _TypeKind.boolType, nullable: nullable);
      case 'array':
        final items = prop['items'] as Map<String, dynamic>?;
        if (items == null) {
          throw StateError('Array missing items schema at $ctx');
        }
        return _TypeSpec(
          kind: _TypeKind.list,
          nullable: nullable,
          element: _parseType(items, '$ctx[]'),
        );
      case 'object':
        final addl = prop['additionalProperties'];
        if (addl is Map<String, dynamic>) {
          return _TypeSpec(
            kind: _TypeKind.map,
            nullable: nullable,
            element: _parseType(addl, '$ctx{}'),
          );
        }
        throw StateError('Inline object without additionalProperties at $ctx: $prop');
      default:
        throw StateError('Unsupported primitive type "$baseType" at $ctx');
    }
  }

  String _refName(String ref, String ctx) {
    const prefix = r'#/$defs/';
    if (!ref.startsWith(prefix)) {
      throw StateError('Unsupported \$ref "$ref" at $ctx');
    }
    final name = ref.substring(prefix.length);
    if (!defs.containsKey(name)) {
      throw StateError('Unknown \$ref target "$name" at $ctx');
    }
    return name;
  }

  String generateWireModels() {
    final b = StringBuffer()
      ..writeln('// GENERATED CODE - DO NOT MODIFY BY HAND.')
      ..writeln('// Source: spec/contracts/management.schema.json (ADR-0004)')
      ..writeln('// Regenerate via: make gen-contracts')
      ..writeln()
      ..writeln('// ignore_for_file: constant_identifier_names, non_constant_identifier_names')
      ..writeln();

    final sortedNames = defs.keys.toList()..sort();

    // 1. String enums
    for (final name in sortedNames) {
      if (!enumDefs.contains(name)) continue;
      _emitStringEnum(b, name, _extractStringEnumValues(defs[name] as Map<String, dynamic>));
    }

    // 2. Non-root tagged unions (MissingMetadataPolicy, NaiveTimestampPolicy, PreservedTimestamp, RoutingDecision)
    for (final name in sortedNames) {
      if (!taggedUnionDefs.contains(name)) continue;
      if (name == 'ManagementRequest' || name == 'ManagementResponse') continue;
      _emitTaggedUnion(b, name, defs[name] as Map<String, dynamic>);
    }

    // 3. Struct DTOs
    for (final name in sortedNames) {
      if (enumDefs.contains(name) || taggedUnionDefs.contains(name)) continue;
      _emitStruct(b, name, defs[name] as Map<String, dynamic>);
    }

    // 4. ManagementRequest sealed hierarchy
    _emitManagementRequestHierarchy(b);

    // 5. ManagementResponse sealed hierarchy
    _emitManagementResponseHierarchy(b);

    return b.toString();
  }

  void _emitStringEnum(StringBuffer b, String name, List<String> values) {
    final enumName = '${name}Dto';
    b.writeln('enum $enumName {');
    for (var i = 0; i < values.length; i++) {
      final v = values[i];
      final ident = _safeDartIdent(_toCamelCase(v));
      final sep = i == values.length - 1 ? ';' : ',';
      b.writeln("  $ident(${_dartStringLiteral(v)})$sep");
    }
    b
      ..writeln()
      ..writeln('  final String wireValue;')
      ..writeln('  const $enumName(this.wireValue);')
      ..writeln()
      ..writeln('  static $enumName fromWire(String raw) {')
      ..writeln('    for (final v in values) {')
      ..writeln('      if (v.wireValue == raw) return v;')
      ..writeln('    }')
      ..writeln("    throw FormatException('Unknown $enumName wire value: \$raw');")
      ..writeln('  }')
      ..writeln('}')
      ..writeln();
  }

  void _emitTaggedUnion(StringBuffer b, String name, Map<String, dynamic> def) {
    final variantsRaw = def['oneOf'] as List<dynamic>;
    final tagKey = _detectTagKey(name, variantsRaw);
    final variants = variantsRaw
        .map((v) => _parseTaggedVariant(
              v as Map<String, dynamic>,
              tagKey: tagKey,
              suffix: 'Dto',
              ctx: name,
              classPrefix: name,
            ))
        .toList();

    final baseClass = '${name}Dto';
    final tagDart = _toCamelCase(tagKey);
    b
      ..writeln('sealed class $baseClass {')
      ..writeln('  const $baseClass();')
      ..writeln('  String get $tagDart;')
      ..writeln('  Map<String, dynamic> toJson();')
      ..writeln()
      ..writeln('  factory $baseClass.fromJson(Map<String, dynamic> json) {')
      ..writeln("    final tag = json[${_dartStringLiteral(tagKey)}]?.toString();")
      ..writeln('    switch (tag) {');
    for (final v in variants) {
      b
        ..writeln('      case ${_dartStringLiteral(v.tagValue)}:')
        ..writeln('        return ${v.className}.fromJson(json);');
    }
    b
      ..writeln('      default:')
      ..writeln("        throw FormatException('Unknown $baseClass $tagKey: \$tag');")
      ..writeln('    }')
      ..writeln('  }')
      ..writeln('}')
      ..writeln();

    for (final v in variants) {
      _emitVariantClass(b, v, baseClass: baseClass, tagDart: tagDart);
    }
  }

  void _emitStruct(StringBuffer b, String name, Map<String, dynamic> def) {
    final className = '${name}Dto';
    final props = (def['properties'] as Map<String, dynamic>?) ?? const {};
    final reqSet = ((def['required'] as List?) ?? const [])
        .map((e) => e.toString())
        .toSet();
    final fields = props.entries
        .map((e) => _parseField(
              e.key,
              e.value as Map<String, dynamic>,
              reqSet.contains(e.key),
              '$name.${e.key}',
            ))
        .toList();

    b.writeln('final class $className {');
    for (final f in fields) {
      b.writeln('  final ${f.type.dartType(enumDefs)} ${f.dartName};');
    }
    b.writeln();
    if (fields.isEmpty) {
      b.writeln('  const $className();');
    } else {
      b.writeln('  const $className({');
      for (final f in fields) {
        if (f.hasExplicitDefault) {
          b.writeln('    this.${f.dartName} = ${f.defaultExpr},');
        } else if (f.type.nullable) {
          b.writeln('    this.${f.dartName},');
        } else {
          b.writeln('    required this.${f.dartName},');
        }
      }
      b.writeln('  });');
    }
    b
      ..writeln()
      ..writeln('  factory $className.fromJson(Map<String, dynamic> json) {')
      ..writeln('    return $className(');
    for (final f in fields) {
      final keyLit = _dartStringLiteral(f.wireName);
      final raw = 'json[$keyLit]';
      final fallback = f.hasExplicitDefault ? f.defaultExpr : null;
      b.writeln(
        '      ${f.dartName}: ${f.type.decodeExpr(raw, enumDefs, fallbackExpr: fallback)},',
      );
    }
    b
      ..writeln('    );')
      ..writeln('  }')
      ..writeln()
      ..writeln('  Map<String, dynamic> toJson() => {');
    for (final f in fields) {
      final keyLit = _dartStringLiteral(f.wireName);
      final enc = f.type.encodeExpr(f.dartName, enumDefs);
      if (f.type.nullable && !f.isRequired) {
        b.writeln('        if (${f.dartName} != null) $keyLit: $enc,');
      } else {
        b.writeln('        $keyLit: $enc,');
      }
    }
    b
      ..writeln('      };')
      ..writeln('}')
      ..writeln();
  }

  void _emitManagementRequestHierarchy(StringBuffer b) {
    b
      ..writeln('sealed class ManagementRequestDto {')
      ..writeln('  const ManagementRequestDto();')
      ..writeln('  String get cmd;')
      ..writeln('  Map<String, dynamic> toJson();')
      ..writeln()
      ..writeln(
        '  factory ManagementRequestDto.fromJson(Map<String, dynamic> json) {',
      )
      ..writeln("    final cmd = json['cmd']?.toString();")
      ..writeln('    switch (cmd) {');
    for (final v in requestVariants) {
      b
        ..writeln('      case ${_dartStringLiteral(v.tagValue)}:')
        ..writeln('        return ${v.className}.fromJson(json);');
    }
    b
      ..writeln('      default:')
      ..writeln("        throw FormatException('Unknown ManagementRequest cmd: \$cmd');")
      ..writeln('    }')
      ..writeln('  }')
      ..writeln('}')
      ..writeln();

    for (final v in requestVariants) {
      _emitVariantClass(b, v, baseClass: 'ManagementRequestDto', tagDart: 'cmd');
    }
  }

  void _emitManagementResponseHierarchy(StringBuffer b) {
    b
      ..writeln('sealed class ManagementResponseDto {')
      ..writeln('  const ManagementResponseDto();')
      ..writeln('  String get status;')
      ..writeln('  Map<String, dynamic> toJson();')
      ..writeln()
      ..writeln(
        '  factory ManagementResponseDto.fromJson(Map<String, dynamic> json) {',
      )
      ..writeln("    final status = json['status']?.toString();")
      ..writeln('    switch (status) {');
    for (final v in responseVariants) {
      b
        ..writeln('      case ${_dartStringLiteral(v.tagValue)}:')
        ..writeln('        return ${v.className}.fromJson(json);');
    }
    b
      ..writeln('      default:')
      ..writeln("        throw FormatException('Unknown ManagementResponse status: \$status');")
      ..writeln('    }')
      ..writeln('  }')
      ..writeln('}')
      ..writeln();

    for (final v in responseVariants) {
      _emitVariantClass(
        b,
        v,
        baseClass: 'ManagementResponseDto',
        tagDart: 'status',
      );
    }
  }

  void _emitVariantClass(
    StringBuffer b,
    _TaggedVariantSpec v, {
    required String baseClass,
    required String tagDart,
  }) {
    final tagKeyLit = _dartStringLiteral(v.tagKey);
    final tagValLit = _dartStringLiteral(v.tagValue);

    b.writeln('final class ${v.className} extends $baseClass {');
    if (v.refTarget != null) {
      final targetDto = '${v.refTarget!}Dto';
      b
        ..writeln('  final $targetDto value;')
        ..writeln()
        ..writeln('  const ${v.className}(this.value);')
        ..writeln()
        ..writeln('  @override')
        ..writeln('  String get $tagDart => $tagValLit;')
        ..writeln()
        ..writeln(
          '  factory ${v.className}.fromJson(Map<String, dynamic> json) =>',
        )
        ..writeln('      ${v.className}($targetDto.fromJson(json));')
        ..writeln()
        ..writeln('  @override')
        ..writeln('  Map<String, dynamic> toJson() => {')
        ..writeln('        $tagKeyLit: $tagValLit,')
        ..writeln('        ...value.toJson(),')
        ..writeln('      };')
        ..writeln('}')
        ..writeln();
      return;
    }

    for (final f in v.fields) {
      b.writeln('  final ${f.type.dartType(enumDefs)} ${f.dartName};');
    }
    b.writeln();
    if (v.fields.isEmpty) {
      b.writeln('  const ${v.className}();');
    } else {
      b.writeln('  const ${v.className}({');
      for (final f in v.fields) {
        if (f.hasExplicitDefault) {
          b.writeln('    this.${f.dartName} = ${f.defaultExpr},');
        } else if (f.type.nullable) {
          b.writeln('    this.${f.dartName},');
        } else {
          b.writeln('    required this.${f.dartName},');
        }
      }
      b.writeln('  });');
    }
    b
      ..writeln()
      ..writeln('  @override')
      ..writeln('  String get $tagDart => $tagValLit;')
      ..writeln()
      ..writeln(
        '  factory ${v.className}.fromJson(Map<String, dynamic> json) {',
      );
    if (v.fields.isEmpty) {
      b.writeln('    return const ${v.className}();');
    } else {
      b.writeln('    return ${v.className}(');
      for (final f in v.fields) {
        final keyLit = _dartStringLiteral(f.wireName);
        final raw = 'json[$keyLit]';
        final fallback = f.hasExplicitDefault ? f.defaultExpr : null;
        b.writeln(
          '      ${f.dartName}: ${f.type.decodeExpr(raw, enumDefs, fallbackExpr: fallback)},',
        );
      }
      b.writeln('    );');
    }
    b
      ..writeln('  }')
      ..writeln()
      ..writeln('  @override')
      ..writeln('  Map<String, dynamic> toJson() => {')
      ..writeln('        $tagKeyLit: $tagValLit,');
    for (final f in v.fields) {
      final keyLit = _dartStringLiteral(f.wireName);
      final enc = f.type.encodeExpr(f.dartName, enumDefs);
      if (f.type.nullable && !f.isRequired) {
        b.writeln('        if (${f.dartName} != null) $keyLit: $enc,');
      } else {
        b.writeln('        $keyLit: $enc,');
      }
    }
    b
      ..writeln('      };')
      ..writeln('}')
      ..writeln();
  }

  String generateApiClient() {
    final b = StringBuffer()
      ..writeln('// GENERATED CODE - DO NOT MODIFY BY HAND.')
      ..writeln(
        '// Source: spec/contracts/management.schema.json + management_golden.json (ADR-0004)',
      )
      ..writeln('// Regenerate via: make gen-contracts')
      ..writeln()
      ..writeln("import '../../models/generated/wire_models.g.dart';")
      ..writeln("import '../../models/orcsync_errors.dart';")
      ..writeln("import '../orcsync_backend.dart';")
      ..writeln()
      ..writeln(
        '/// Strongly-typed management RPC client wrapping [OrcsyncBackend].',
      )
      ..writeln('class OrcsyncApiClient {')
      ..writeln('  final OrcsyncBackend backend;')
      ..writeln()
      ..writeln('  const OrcsyncApiClient(this.backend);')
      ..writeln()
      ..writeln('  Future<T> _execute<T extends ManagementResponseDto>(')
      ..writeln('    ManagementRequestDto request,')
      ..writeln('    String expectedStatus,')
      ..writeln('  ) async {')
      ..writeln('    final raw = await backend.sendCommand(request.toJson());')
      ..writeln("    if (raw['status'] == 'error') {")
      ..writeln('      final err = CoreErrorDto.fromJson(raw);')
      ..writeln('      throw OrcsyncBackendException(')
      ..writeln('        code: err.code.wireValue,')
      ..writeln('        disposition: err.disposition.wireValue,')
      ..writeln('        message: err.message,')
      ..writeln('      );')
      ..writeln('    }')
      ..writeln('    final parsed = ManagementResponseDto.fromJson(raw);')
      ..writeln('    if (parsed is T) {')
      ..writeln('      return parsed;')
      ..writeln('    }')
      ..writeln('    throw FormatException(')
      ..writeln(
        "      'Command \${request.cmd} expected status \$expectedStatus but got \${parsed.status}',",
      )
      ..writeln('    );')
      ..writeln('  }')
      ..writeln();

    for (final req in requestVariants) {
      final respStatus = cmdRespMap[req.tagValue];
      if (respStatus == null) {
        throw StateError(
          'Missing command_response_map entry for request cmd "${req.tagValue}"',
        );
      }
      final resp = responseVariantsByStatus[respStatus];
      if (resp == null) {
        throw StateError(
          'Unknown response status "$respStatus" mapped from cmd "${req.tagValue}"',
        );
      }

      final methodName = _toCamelCase(req.tagValue);
      final String returnType;
      final String unwrapExpr;
      if (resp.refTarget != null) {
        returnType = 'Future<${resp.refTarget!}Dto>';
        unwrapExpr = 'res.value';
      } else if (resp.isSingleItemsList) {
        final listType = resp.fields.first.type.dartType(enumDefs);
        returnType = 'Future<$listType>';
        unwrapExpr = 'res.items';
      } else if (resp.isUnit) {
        returnType = 'Future<void>';
        unwrapExpr = '';
      } else {
        returnType = 'Future<${resp.className}>';
        unwrapExpr = 'res';
      }

      if (req.fields.isEmpty) {
        b.writeln('  $returnType $methodName() async {');
      } else {
        b.writeln('  $returnType $methodName({');
        for (final f in req.fields) {
          if (f.hasExplicitDefault) {
            b.writeln(
              '    ${f.type.dartType(enumDefs)} ${f.dartName} = ${f.defaultExpr},',
            );
          } else if (f.type.nullable) {
            b.writeln('    ${f.type.dartType(enumDefs)} ${f.dartName},');
          } else {
            b.writeln('    required ${f.type.dartType(enumDefs)} ${f.dartName},');
          }
        }
        b.writeln('  }) async {');
      }

      final reqCtorArgs = req.fields
          .map((f) => '${f.dartName}: ${f.dartName}')
          .join(', ');
      final reqExpr = req.fields.isEmpty
          ? 'const ${req.className}()'
          : '${req.className}($reqCtorArgs)';

      if (resp.isUnit) {
        b
          ..writeln(
            '    await _execute<${resp.className}>($reqExpr, ${_dartStringLiteral(resp.tagValue)});',
          )
          ..writeln('  }')
          ..writeln();
      } else {
        b
          ..writeln(
            '    final res = await _execute<${resp.className}>($reqExpr, ${_dartStringLiteral(resp.tagValue)});',
          )
          ..writeln('    return $unwrapExpr;')
          ..writeln('  }')
          ..writeln();
      }
    }

    b.writeln('}');
    return b.toString();
  }
}

String _toPascalCase(String snake) {
  return snake
      .split('_')
      .where((p) => p.isNotEmpty)
      .map((p) => '${p[0].toUpperCase()}${p.substring(1)}')
      .join();
}

String _toCamelCase(String snake) {
  final pascal = _toPascalCase(snake);
  if (pascal.isEmpty) return pascal;
  return '${pascal[0].toLowerCase()}${pascal.substring(1)}';
}

const Set<String> _dartKeywords = {
  'default',
  'in',
  'is',
  'as',
  'continue',
  'break',
  'class',
  'enum',
  'extends',
  'return',
  'switch',
  'case',
  'for',
  'while',
  'do',
  'if',
  'else',
  'var',
  'final',
  'const',
  'void',
  'null',
  'true',
  'false',
  'new',
  'this',
  'super',
  'try',
  'catch',
  'throw',
  'with',
};

String _safeDartIdent(String name) =>
    _dartKeywords.contains(name) ? '${name}Value' : name;

String _dartStringLiteral(String s) {
  final escaped = s
      .replaceAll('\\', '\\\\')
      .replaceAll("'", "\\'")
      .replaceAll('\$', '\\\$')
      .replaceAll('\n', '\\n');
  return "'$escaped'";
}
