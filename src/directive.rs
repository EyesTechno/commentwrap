//! Comments that a program reads, such as `eslint-disable` or `noqa`. They stay in their line.

const STARTS: &[&str] = &[
    "!",
    "biome-",
    "c8 ",
    "checkov:",
    "clang-format",
    "clang-tidy",
    "codespell",
    "cSpell",
    "cspell",
    "deno-",
    "dprint-",
    "endregion",
    "eslint",
    "exported ",
    "fmt:",
    "global ",
    "globals ",
    "go:",
    "hadolint",
    "import ",
    "isort",
    "istanbul",
    "jshint",
    "jslint",
    "language=",
    "lint:",
    "mypy:",
    "nolint",
    "NOLINT",
    "nosec",
    "noqa",
    "noinspection",
    "oxlint",
    "pragma",
    "prettier-",
    "pylint:",
    "pyright:",
    "region",
    "renovate",
    "rubocop:",
    "ruff:",
    "shellcheck",
    "sourceMappingURL",
    "sourceURL",
    "standard:",
    "swiftlint",
    "tslint:",
    "tsc:",
    "type:",
    "v8 ",
    "vim:",
    "vi:",
    "vite-",
    "webpack",
    "yamllint",
    "yaml-language-server",
    "yapf:",
    "-*-",
    "+build",
    "export ",
    "cgo ",
    "IWYU",
    "cppcheck",
    "coverage:",
    "spellchecker:",
    "kics-",
    "trivy:",
    "tflint-",
    "zizmor:",
    "nosemgrep",
    "skipcq",
    "NOSONAR",
    "GCOVR",
    "LCOV",
    "extern ",
    "Output:",
    "Unordered output:",
    "Deprecated:",
    "@ts-",
    "@flow",
    "@jsx",
    "@vitest-",
    "@jest-",
    "@vite-",
    "@prettier",
    "@format",
    "@generated",
    "@charset",
    "@__",
    "#__",
    "@schema",
    "@cc_on",
    "@noflow",
    "@refresh",
    "$Flow",
    "CHECK:",
    "CHECK-",
    "CHECKSTYLE",
    "RUN:",
    "bearer:",
    "expected-",
    "flake8:",
    "formatter:",
    "@formatter:",
    "gitleaks:",
    "ktlint",
    "pyre-",
    "pyrefly:",
    "pytype:",
    "rome-",
    "semgrep",
    "spotless:",
    "stylelint-",
    "swift-format",
    "tfsec:",
    "ty:",
    "x-release-please",
];
/// A comment with one of these is a licence or a generated part, and is left alone.
const FIXED_TEXTS: &[&str] = &[
    "Copyright",
    "copyright ",
    "SPDX-",
    "@license",
    "@preserve",
    "All rights reserved",
    "Licensed under",
    "DO NOT EDIT",
    // With it, helm-docs keeps the lines of a description.
    "@raw",
    // The parts of the usual licences, which can be in a comment without the word "Copyright".
    "Distributed under the",
    "distributed under the",
    "GNU Affero General",
    "GNU General Public",
    "GNU Lesser General",
    "Mozilla Public License",
    "Permission is hereby granted",
    "Redistribution and use in source",
    "SOFTWARE IS PROVIDED",
    "This program is free software",
    "Use of this source code is governed",
];

pub fn is_directive(text: &str) -> bool {
    // This is asked for each word, so most of the list is discarded with one byte.
    let first_byte = text.as_bytes().first();
    is_marker(text) || STARTS.iter().any(|start| start.as_bytes().first() == first_byte && text.starts_with(start))
}

/// `+optional`, `+listType=map` and `+kubebuilder:object:root=true`, from which other programs write
/// the definitions of Kubernetes.
fn is_marker(text: &str) -> bool {
    let Some(marker) = text.strip_prefix('+') else { return false };
    marker.starts_with(|character: char| character.is_ascii_lowercase())
        && (!marker.contains(' ') || marker.split([' ', ',']).next().is_some_and(|name| name.contains([':', '='])))
}

pub fn is_licence(lines: &[&str]) -> bool {
    lines.iter().any(|line| FIXED_TEXTS.iter().any(|text| line.contains(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_is_not_the_middle_of_a_sentence() {
        for line in ["+optional", "+listType=map", "+kubebuilder:printcolumn:name=\"Age of it\",type=date"] {
            assert!(is_directive(line), "{line}");
        }
        for line in ["+200 keeps the regular", "+x pixels to the right", "+ the last one"] {
            assert!(!is_directive(line), "{line}");
        }
    }
}
