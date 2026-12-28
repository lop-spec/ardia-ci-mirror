pub(crate) fn append_features(args: &mut Vec<String>) {
    args.push("--enable-features=Canvas2dDeferredFlush".into());
    // Chromium 132+ raises Windows text contrast to 1.0, which over-sharpens CJK
    // glyphs on displays with aggressive ClearType contrast settings.
    args.push("--text-contrast=0.5".into());
    args.push("--text-gamma=0.0".into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_launch_uses_calm_text_contrast() {
        let mut args = Vec::new();
        append_features(&mut args);
        assert!(args.contains(&"--text-contrast=0.5".to_owned()));
        assert!(args.contains(&"--text-gamma=0.0".to_owned()));
    }
}
