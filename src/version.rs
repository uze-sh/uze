//! The version as a person reads it.
//!
//! A preview built by `preview.yml` keeps the number of the tree it came
//! from, so its label is the only thing that tells it from the release.
//! What a machine reads (the lock, the caches, the updater, telemetry)
//! takes `CARGO_PKG_VERSION` itself and never this.

use std::sync::LazyLock;

/// Set by `build.rs`, empty on every build that was given no label.
const BUILD_LABEL: &str = env!("UZE_BUILD_LABEL");

/// `1.0.0`, or `1.0.0 (preview abc1234)` on a labelled build.
pub fn displayed() -> &'static str {
    static DISPLAYED: LazyLock<String> =
        LazyLock::new(|| labelled(env!("CARGO_PKG_VERSION"), BUILD_LABEL));
    &DISPLAYED
}

fn labelled(version: &str, label: &str) -> String {
    if label.is_empty() {
        version.to_owned()
    } else {
        format!("{version} ({label})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_without_a_label_reads_as_its_plain_version() {
        assert_eq!(labelled("1.0.0-beta.27", ""), "1.0.0-beta.27");
    }

    #[test]
    fn a_label_follows_the_version_as_a_word_of_its_own() {
        let displayed = labelled("1.0.0-beta.27", "preview abc1234");
        assert_eq!(displayed, "1.0.0-beta.27 (preview abc1234)");
        // How the installers and the updater recognise a binary.
        assert!(
            displayed
                .split_whitespace()
                .any(|word| word == "1.0.0-beta.27")
        );
    }
}
