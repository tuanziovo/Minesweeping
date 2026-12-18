# Keep Rust JNI bridge and native entry methods
-keep class io.github.logicmine.sweep.NativeBridge {
    native <methods>;
    *;
}
-keep class io.github.logicmine.sweep.MainActivity {
    public *;
}
-keep class io.github.logicmine.sweep.ComposeMainActivity {
    *;
}
