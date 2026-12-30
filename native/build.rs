use std::{env, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assistant.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        embed_resource::compile("assistant.rc", embed_resource::NONE)
            .manifest_required().expect("无法嵌入应用图标");
    }
    for path in [
        "web",
        "packages/web-bridge/client",
        "../package-lock.json",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=NODE_BINARY");
    let result = Command::new(env::var_os("NODE_BINARY").unwrap_or_else(|| "node".into()))
        .arg("web/build.mjs")
        .arg(env::var_os("OUT_DIR").unwrap())
        .status();
    assert!(
        result.is_ok_and(|s| s.success()),
        "请安装 Node.js 并在仓库根目录执行 npm ci，再构建内置页面"
    );
}
