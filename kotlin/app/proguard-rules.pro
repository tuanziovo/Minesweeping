# Keep kotlinx.serialization generated serializers and annotations
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt

-keepclassmembers class kotlinx.serialization.json.** {
    *** Companion;
}
-keepclasseswithmembers class kotlinx.serialization.json.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class com.minesweeper.game.**$$serializer { *; }
-keepclassmembers class com.minesweeper.game.** {
    *** Companion;
}
-keepclasseswithmembers class com.minesweeper.game.** {
    kotlinx.serialization.KSerializer serializer(...);
}
