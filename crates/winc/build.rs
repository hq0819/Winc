//! 构建脚本：把应用图标嵌入 Windows 的 `winc.exe`，文件管理器、文件关联和任务栏都从这里取图标。
//!
//! MSVC 目标直接生成链接器接受的 `.res`；GNU 目标用 mingw 的 `windres` 编译成 COFF 对象。
//! 没有 `windres` 时跳过（程序照常运行，只是没有图标）。

#[path = "build_icon.rs"]
mod build_icon;

use std::env::var;
use std::path::Path;
use std::process::Command;

/// 图标组的资源编号，运行时按此编号加载窗口图标（见 `App::resumed`）。
const ICON_GROUP: u16 = 1;
/// 应用图标的路径，相对于本 crate 的目录。
const ICO: &str = "../winc-app/assets/winc.ico";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_icon.rs");
    println!("cargo:rerun-if-changed={ICO}");
    println!("cargo:rerun-if-env-changed=WINDRES");

    if !var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        return;
    }
    let out = Path::new(&var("OUT_DIR").expect("Cargo 总是设置 OUT_DIR")).to_path_buf();
    if var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc") {
        let ico = std::fs::read(ICO).expect("读取应用图标");
        let resource = build_icon::icon_resources(&ico, ICON_GROUP).expect("解析应用图标");
        let path = out.join("winc.res");
        std::fs::write(&path, resource).expect("写入资源文件");
        println!("cargo:rustc-link-arg-bin=winc={}", path.display());
        return;
    }

    // GNU 目标：写一个引用 ICO 的资源脚本，用 windres 编成 COFF 对象再链接。
    let Ok(ico) = std::fs::canonicalize(ICO) else {
        return;
    };
    let script = out.join("winc.rc");
    let source = format!(
        "{ICON_GROUP} ICON \"{}\"\n",
        ico.to_string_lossy().replace('\\', "/")
    );
    if std::fs::write(&script, source).is_err() {
        return;
    }
    let object = out.join("winc_icon.o");
    let windres = var("WINDRES").unwrap_or_else(|_| "windres".to_owned());
    let built = Command::new(windres)
        .args(["-O", "coff"])
        .arg("-i")
        .arg(&script)
        .arg("-o")
        .arg(&object)
        .status()
        .is_ok_and(|status| status.success());
    if built {
        println!("cargo:rustc-link-arg-bin=winc={}", object.display());
    }
}
