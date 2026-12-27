# Keep Firebase / ML Kit ComponentRegistrar implementations discovered via manifest reflection
-keep class * implements com.google.firebase.components.ComponentRegistrar { *; }
-keep class com.google.mlkit.common.internal.** { *; }
-keep class com.google.mlkit.common.sdkinternal.** { *; }
-keep class com.google.mlkit.vision.codescanner.** { *; }
-keep class com.google.android.gms.internal.mlkit_code_scanner.** { *; }
-keep class com.google.android.gms.internal.mlkit_common.** { *; }

# Keep ORCSync Android native entrypoints, foreground service, SAF bridge, and Wi-Fi Direct manager
-keep class com.orcsync.orcsync_app.** { *; }
