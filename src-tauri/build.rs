fn main() {
    // 画面(src/)はバイナリへ埋め込まれるので、画面だけを直した場合も作り直す。
    println!("cargo:rerun-if-changed=../src");
    tauri_build::build()
}
