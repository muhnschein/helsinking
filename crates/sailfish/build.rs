// SPDX-License-Identifier: GPL-3.0-or-later
use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=cpp/device.cpp");
    println!("cargo:rerun-if-changed=protocols/surface-extension.xml");
    println!("cargo:rerun-if-env-changed=QT_INCLUDE_PATH");
    println!("cargo:rerun-if-env-changed=DEVICE_LIBRARY_PATH");
    if env::var_os("CARGO_FEATURE_DEVICE").is_none() {
        return;
    }
    let qt = PathBuf::from(env::var_os("QT_INCLUDE_PATH").unwrap_or_else(|| "/usr/include/qt5".into()));
    let mut build = cc::Build::new();
    build.cpp(true).std("c++14").file("cpp/device.cpp").include(&qt);
    for module in ["QtCore", "QtQml", "QtNetwork", "QtSensors"] {
        build.include(qt.join(module));
    }
    build.define("QT_NO_KEYWORDS", None).flag_if_supported("-fPIC").compile("helsinking_device");
    if let Some(path) = env::var_os("DEVICE_LIBRARY_PATH") {
        println!("cargo:rustc-link-search=native={}", PathBuf::from(path).display());
    }
    for library in ["Qt5Sensors", "Qt5Qml", "Qt5Core", "pulse-simple"] {
        println!("cargo:rustc-link-lib=dylib={library}");
    }
}
