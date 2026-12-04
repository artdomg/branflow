fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/audio/macos_tap.m");
        println!("cargo:rerun-if-changed=src/calendar/macos_calendar.m");
        cc::Build::new()
            .file("src/audio/macos_tap.m")
            .file("src/calendar/macos_calendar.m")
            .flag("-fobjc-arc")
            .flag("-mmacosx-version-min=14.2")
            .compile("macos_tap");

        println!("cargo:rustc-link-lib=framework=CoreAudio");
        println!("cargo:rustc-link-lib=framework=AudioToolbox");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=AVFoundation");
        println!("cargo:rustc-link-lib=framework=EventKit");
    }

    tauri_build::build()
}
