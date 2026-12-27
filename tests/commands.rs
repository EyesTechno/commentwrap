//! Runs the program as a person or a CI job would.

mod common;

use common::{assert_unchanged, command, run, wrapped, Folder};
use std::fs;

#[test]
fn a_long_line_becomes_several_with_the_same_mark() {
    assert_eq!(
        wrapped("rust", "    /// Gives the first value that the caller asked for.\n    fn a() {}\n"),
        "    /// Gives the first value that the\n    /// caller asked for.\n    fn a() {}\n"
    );
    assert_eq!(
        wrapped("python", "# Gives the first value that the caller asked for.\n"),
        "# Gives the first value that the caller\n# asked for.\n"
    );
}

#[test]
fn what_does_not_fit_goes_to_the_next_line_of_the_same_paragraph() {
    assert_eq!(
        wrapped("go", "// This line of the text is a little too long and\n// goes on here.\n//\n// Another one.\n"),
        "// This line of the text is a little too\n// long and goes on here.\n//\n// Another one.\n"
    );
}

#[test]
fn a_break_that_the_author_wanted_stays() {
    let input = "# Short line.\n# this one is a little too long for the width.\n# Last line.\n";
    let output = "# Short line.\n# this one is a little too long for the\n# width.\n# Last line.\n";
    assert_eq!(wrapped("yaml", input), output);
}

#[test]
fn a_block_comment_in_one_line_opens_only_if_it_does_not_fit() {
    assert_eq!(
        wrapped("ts", "  /** The name that the page shows to the visitors. */\n  a: string;\n"),
        "  /**\n   * The name that the page shows to the\n   * visitors.\n   */\n  a: string;\n"
    );
    assert_unchanged("ts", "/** The name. */\n");
}

#[test]
fn lists_and_tags_keep_their_indentation() {
    let input = "\
/**
 * @param {string} name the name that the page shows
 * - one item that is too long for the line
 */
";
    let output = "\
/**
 * @param {string} name the name that
 *   the page shows
 * - one item that is too long for the
 *   line
 */
";
    assert_eq!(wrapped("js", input), output);
}

#[test]
fn code_tables_and_drawings_do_not_change() {
    assert_unchanged("rust", "/// ```\n/// let a = first_function(second_function(1, 2));\n/// ```\n");
    assert_unchanged("js", "// const a = firstFunction(secondFunction(1, 2));\n");
    assert_unchanged("js", "/**\n * @example\n * call the function with the name and the page\n */\n");
    assert_unchanged("rust", "/// | the first column | the second column of it |\n");
    assert_unchanged("rust", "/// Name | Text\n/// --- | ---\n/// width | the longest line that it can have\n");
    assert_unchanged("go", "// name | text of it\n// width | the longest line that it can have\n");
    assert_unchanged("go", "// client ---> the server of the page ---> database\n");
    assert_unchanged("yaml", "# image: registry.example.com/team/project/image:latest\n");
}

#[test]
fn formulas_and_drawings_of_doxygen_do_not_change() {
    assert_unchanged("c", "/**\n * @f[\n *   \\sum a + the width of all the pages of it\n * @f]\n */\n");
    assert_unchanged("cpp", "/// \\dot\n/// digraph { the_first_page -> the_second_page }\n/// \\enddot\n");
    assert_unchanged("c", "/**\n * \\verbatim\n * @this is what the program says at the end\n * \\endverbatim\n */\n");
    // The text after the block is text again.
    assert_eq!(
        wrapped("cpp", "/// \\code{.cpp}\n/// a();\n/// \\endcode\n/// Gives the first value that the caller wants.\n"),
        "/// \\code{.cpp}\n/// a();\n/// \\endcode\n/// Gives the first value that the\n/// caller wants.\n"
    );
}

#[test]
fn comments_for_other_programs_do_not_change() {
    assert_unchanged("ts", "// eslint-disable-next-line no-console, no-alert, no-eval\n");
    assert_unchanged("python", "# noqa: E501 because this line is really too long\n");
    assert_unchanged("go", "//go:generate stringer -type=Pill -output=pill_string.go\n");
    assert_unchanged("shell", "#!/usr/bin/env -S bash -euo pipefail -o errtrace\n");
    assert_unchanged("c", "/* Copyright 2026 The authors of this long program */\n");
    // These are for the line below, or compared with what a compiler says.
    assert_unchanged("js", "// $FlowFixMe[incompatible-type] this is not the type of the value\n");
    assert_unchanged("cpp", "// CHECK-NEXT: this is what the compiler has to say here\n");
    assert_unchanged("python", "# pyre-fixme[7]: this is not the type of the value\n");
}

#[test]
fn a_part_of_a_licence_does_not_change() {
    assert_unchanged("go", "// Use of this source code is governed by the terms of the file LICENSE.\n");
    assert_unchanged("python", "# By the authors\n\n# This program is free software: you can change it.\n");
}

#[test]
fn text_inside_a_string_does_not_change() {
    assert_unchanged("python", "a = \"\"\"\n# This is text of the program, and not a comment.\n\"\"\"\n");
    assert_unchanged("shell", "cat <<END\n# This is text of the program, and not a comment.\nEND\n");
    assert_unchanged("yaml", "run: |\n  # This is text of the program, and not a comment.\n");
}

#[test]
fn the_marks_of_a_block_go_to_their_own_lines_if_that_is_enough() {
    assert_eq!(
        wrapped("java", "  /** Gives the value that we want now. */\n"),
        "  /**\n   * Gives the value that we want now.\n   */\n"
    );
    assert_unchanged("java", "  /** https://example.com/an/address/that/is/long */\n");
    assert_unchanged("java", "  /** Gives the value that we want now. **/\n");
}

#[test]
fn code_with_spaces_is_one_word_and_no_line_starts_like_a_list() {
    assert_eq!(
        wrapped("rust", "/// This text of mine has `a code with spaces`.\n"),
        "/// This text of mine has\n/// `a code with spaces`.\n"
    );
    assert_eq!(
        wrapped("js", "// It is the same since version number 2. Then it changed.\n"),
        "// It is the same since version\n// number 2. Then it changed.\n"
    );
}

#[test]
fn a_line_that_starts_with_a_link_goes_on_with_the_one_before() {
    // The link did not fit in the line before, so nobody wanted that break.
    let input = "\
// The name of the page that it shows, like in
// {@link Some other page} and in the others that are there.
";
    let output = "\
// The name of the page that it shows,
// like in {@link Some other page} and
// in the others that are there.
";
    assert_eq!(wrapped("js", input), output);
}

#[test]
fn lines_that_start_with_code_in_braces_are_not_a_list() {
    let input = "\
// The first value that it can have here is the
// {@code null} value of the page that it has
// {@code null} again, as in the other pages.
";
    let output = "\
// The first value that it can have here
// is the {@code null} value of the page
// that it has {@code null} again, as in
// the other pages.
";
    assert_eq!(wrapped("java", input), output);
}

#[test]
fn the_rest_of_a_sentence_can_look_like_code() {
    assert_eq!(
        wrapped("java", "/**\n * This class was made by org.example.pages.Reader\n * from the file Page.java.\n */\n"),
        "/**\n * This class was made by\n * org.example.pages.Reader from the\n * file Page.java.\n */\n"
    );
    assert_eq!(
        wrapped("go", "// It removes the headers of the page, like\n// \"Content-Type\", \"Accept\", and the date.\n"),
        "// It removes the headers of the page,\n// like \"Content-Type\", \"Accept\", and\n// the date.\n"
    );
}

#[test]
fn a_paragraph_that_would_change_again_does_not_stop_the_others() {
    // The first one would have a line with only `tracking:`, which looks like the name of a setting.
    let first = "// Reads all the values without any path tracking:\n// no page is made for each one.\n//\n";
    let output = wrapped("go", &format!("{first}// Gives the first value that the caller wants.\n"));
    assert_eq!(output, format!("{first}// Gives the first value that the caller\n// wants.\n"));
    assert_eq!(wrapped("go", &output), output);
}

#[test]
fn the_text_can_have_one_space_more() {
    let input = "\
/** Gives the first value that the caller
 *  wants, or the last one if it is not in the list.
 *  It can be empty.
 *
 *      get(name)
 *
 * @return the value
 */
";
    let output = "\
/** Gives the first value that the
 *  caller wants, or the last one if it
 *  is not in the list. It can be empty.
 *
 *      get(name)
 *
 * @return the value
 */
";
    assert_eq!(wrapped("typescript", input), output);
    let below_a_title = "// Pages:\n//   the first of the pages that the caller wants\n";
    assert_eq!(wrapped("typescript", below_a_title), below_a_title);
}

#[test]
fn the_markers_of_kubernetes_keep_their_line() {
    let input = "\
// The number of pages that the server can have
// +optional
// +kubebuilder:validation:XValidation:rule=\"self > 1\"
";
    let output = "\
// The number of pages that the server
// can have
// +optional
// +kubebuilder:validation:XValidation:rule=\"self > 1\"
";
    assert_eq!(wrapped("go", input), output);
}

#[test]
fn the_text_around_a_link_that_does_not_fit_is_wrapped() {
    let link = "https://example.org/the/first/of/the/pages/that/we/have";
    let input = format!("// Gives the value of the first page, as {link} says, or null if there is none.\n");
    let output = format!("// Gives the value of the first page, as\n// {link}\n// says, or null if there is none.\n");
    assert_eq!(wrapped("go", &input), output);
    assert_eq!(wrapped("go", &output), output);
    assert_unchanged("go", &format!("// Ref: {link}\n"));
}

#[test]
fn a_link_keeps_its_line() {
    for link in ["https://example.org/a", "Ref: https://example.org/pages"] {
        let input = format!("// The number of pages that the server can have.\n// {link}\n");
        let output = format!("// The number of pages that the server\n// can have.\n// {link}\n");
        assert_eq!(wrapped("go", &input), output);
    }
}

#[test]
fn a_title_is_not_joined_with_the_line_before() {
    let input = "// Gives the first value that the caller wants\n// Example:\n//     get(name)\n";
    let output = "// Gives the first value that the caller\n// wants\n// Example:\n//     get(name)\n";
    assert_eq!(wrapped("go", input), output);
}

#[test]
fn the_descriptions_of_a_helm_chart_are_text() {
    let input = "\
# -- The number of pages that the server can have
# @default -- the number of pages of the machine where it is
pages: 3

## The number of names that the server can have
## @param names The number of names that the server has
names: 3

# -- The first of the lines that the server writes
# @raw
lines: 3
";
    let output = "\
# -- The number of pages that the server
# can have
# @default -- the number of pages of the machine where it is
pages: 3

## The number of names that the server
## can have
## @param names The number of names that the server has
names: 3

# -- The first of the lines that the server writes
# @raw
lines: 3
";
    assert_eq!(wrapped("yaml", input), output);
}

#[test]
fn code_with_a_sentence_inside_does_not_change() {
    let yaml = "\
# - name: \"The first of the pages is in the list\"
#   when: \"'page' in the_names or is_the_first\"
#   text: it is only used when the page is new
#   count: 3
";
    let python = "\
# if page not in names and (is_new or is_the_first):
#     save(page)
";
    let javascript = "\
// const text = \"the page is not in the list of names\"
// save(page, text); // it is the first of the pages
";
    for (language, code) in [("yaml", yaml), ("python", python), ("javascript", javascript)] {
        assert_eq!(wrapped(language, code), code);
    }
}

#[test]
fn the_tags_of_html_are_part_of_the_sentence() {
    let input = "\
/**
 * Gives the value of <code>page.get(a, b)</code>.<br>
 * It is explained in the <a href=\"a.html\">list of the pages</a>.
 */
";
    let output = "\
/**
 * Gives the value of
 * <code>page.get(a, b)</code>.<br>
 * It is explained in the
 * <a href=\"a.html\">list of the
 * pages</a>.
 */
";
    assert_eq!(wrapped("java", input), output);
}

#[test]
fn code_after_a_full_line_of_text_does_not_change() {
    let text = "# This is how you add the page of a user\n";
    assert_unchanged("python", &format!("{text}# pages[\"name\"] = page_of_the_user(user, name)\n"));
    assert_unchanged("shell", &format!("{text}# [.pages[].size | select(. != null)] | add > 1000\n"));
    assert_unchanged("yaml", &format!("{text}# name: registry.example.com/team/page:latest\n"));
}

#[test]
fn the_last_paragraph_of_a_block_is_text_with_any_words() {
    assert_eq!(
        wrapped("java", "/**\n * Ordered names, empty for pages without titles.\n */\n"),
        "/**\n * Ordered names, empty for pages\n * without titles.\n */\n"
    );
    assert_eq!(
        wrapped("java", "/**\n * @return {@code true} for {@code MAKE PAGE name}\n */\n"),
        "/**\n * @return {@code true} for\n *   {@code MAKE PAGE name}\n */\n"
    );
}

#[test]
fn windows_line_ends_stay() {
    assert_eq!(
        wrapped("c", "// Gives the first value that the caller wants.\r\nint a;\r\n"),
        "// Gives the first value that the caller\r\n// wants.\r\nint a;\r\n"
    );
    // A file with the two kinds.
    assert_unchanged("c", "// One line.\r\n// Another.\nint a;\n");
}

#[test]
fn the_documentation_of_a_variable_in_python_keeps_its_mark() {
    assert_eq!(
        wrapped("python", "#: Gives the first value that the caller wants.\na = 1\n"),
        "#: Gives the first value that the caller\n#: wants.\na = 1\n"
    );
}

#[test]
fn fill_joins_short_lines() {
    let output = run(&["--lang", "go", "--fill"], "// One line that is\n// short, and\n// another.\n");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "// One line that is short, and another.\n");
}

#[test]
fn fill_joins_the_sentences_only_if_one_is_too_long() {
    let fill = |input: &str| String::from_utf8(run(&["--lang", "go", "-w", "40", "--fill"], input).stdout).unwrap();
    let output = "// Gives the first page that is in the\n// list. It can be empty.\n";
    assert_eq!(fill("// Gives the first page that is in the list.\n// It can be empty.\n"), output);
    assert_eq!(fill(output), output);
    let short_sentences = "// Gives the first page.\n// It can be empty.\n";
    assert_eq!(fill(short_sentences), short_sentences);
}

#[test]
fn the_documentation_in_xml_is_text() {
    let input = "\
/// <summary>Gives the first value of all.</summary>
/// <param name=\"a\">The first value that we want.</param>
/// <include file=\"pages.xml\" path=\"docs/a\"/>
";
    let output = "\
/// <summary>Gives the first value of
/// all.</summary>
/// <param name=\"a\">The first value that
/// we want.</param>
/// <include file=\"pages.xml\" path=\"docs/a\"/>
";
    assert_eq!(wrapped("cpp", input), output);
}

#[test]
fn a_folder_is_rewritten_without_what_others_wrote() {
    let folder = Folder::new("folder");
    let long = "// Gives the first value that the caller wants.\n";
    let own = folder.write("src/own.go", long);
    let others = folder.write("vendor/others.go", long);
    let generated = folder.write("src/made.go", &format!("// Code generated by a tool. DO NOT EDIT.\n\n{long}"));
    let output = command().args(["-w", "40"]).arg(&folder.0).output().unwrap();
    assert!(output.status.success());
    assert_eq!(fs::read_to_string(own).unwrap(), "// Gives the first value that the caller\n// wants.\n");
    assert_eq!(fs::read_to_string(others).unwrap(), long);
    assert!(fs::read_to_string(generated).unwrap().ends_with(long));
}

#[test]
fn check_changes_nothing_and_fails() {
    let folder = Folder::new("check");
    let long = "// Gives the first value that the caller wants.\n";
    let file = folder.write("a.go", long);
    let check = |width: &str| command().args(["--check", "-w", width]).arg(&file).output().unwrap().status.code();
    assert_eq!(check("40"), Some(1));
    assert_eq!(fs::read_to_string(&file).unwrap(), long);
    assert_eq!(check("80"), Some(0));
}

#[test]
fn wrong_use_is_explained() {
    let message = |arguments: &[&str]| {
        let output = run(arguments, "a");
        assert_eq!(output.status.code(), Some(2));
        String::from_utf8(output.stderr).unwrap()
    };
    assert!(message(&["--widht", "3"]).contains("unknown option '--widht'"));
    assert!(message(&["--lang", "cobol"]).contains("--lang needs one of these: c, cpp, go"));
    assert!(message(&["-w", "no"]).contains("-w needs a number"));
    assert!(message(&["--lang", "go", "-w"]).contains("-w needs a number"));
}

#[test]
fn a_string_without_end_changes_nothing() {
    let output = run(&["--lang", "go", "-w", "20"], "a := 1\nb := `text\n// a comment that is long\n");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr).unwrap().contains("what starts in line 2 has no end"));
}

#[test]
fn text_next_to_code_is_wrapped_and_the_code_is_not() {
    assert_eq!(
        wrapped("yaml", "# This is the text that explains the setting below.\n# limits:\n#   cpu: 100m\n"),
        "# This is the text that explains the\n# setting below.\n# limits:\n#   cpu: 100m\n"
    );
}

#[test]
fn the_stars_of_a_block_can_be_below_its_slash() {
    assert_eq!(
        wrapped("c", "/*\n* Gives the first value that the caller wants.\n*/\n"),
        "/*\n* Gives the first value that the caller\n* wants.\n*/\n"
    );
}

#[test]
fn a_block_comment_without_stars_keeps_its_shape() {
    assert_eq!(
        wrapped("c", "  /* This is the text of a comment that is long,\n  and it goes on here. */\n  a();\n"),
        "  /* This is the text of a comment that\n  is long, and it goes on here. */\n  a();\n"
    );
    assert_eq!(
        wrapped(
            "go",
            "/*\n\tThis is the text of a comment that is long.\n\n\t\tcode of an example, which stays as it is\n*/\n"
        ),
        "/*\n\tThis is the text of a comment that\n\tis long.\n\n\t\tcode of an example, which stays as it is\n*/\n"
    );
    assert_eq!(
        wrapped("java", "/* This is the text of a comment that is long.\n*/\n"),
        "/* This is the text of a comment that is\n   long.\n*/\n"
    );
}

#[test]
fn a_block_comment_can_end_with_two_stars() {
    assert_eq!(
        wrapped("c", "/** @file\n  Gives the first value that the caller wants.\n\n**/\n"),
        "/** @file\n  Gives the first value that the caller\n  wants.\n\n**/\n"
    );
    assert_eq!(
        wrapped("c", "/*\n  Gives the first value that the caller **wants***/\n"),
        "/*\n  Gives the first value that the\n  caller **wants***/\n"
    );
}

#[test]
fn commented_settings_with_texts_are_not_joined() {
    assert_unchanged("yaml", "# next_page: Go to the page that is after this one.\n# last_page: Go to the last page\n");
}

#[test]
fn the_text_of_a_tag_goes_on_in_its_column() {
    assert_eq!(
        wrapped("c", "/**\n * @param[in]   size    The size of the page in bytes.\n * @retval OK   Done.\n */\n"),
        "/**\n * @param[in]   size    The size of the\n *                      page in bytes.\n * @retval OK   Done.\n */\n"
    );
}

#[test]
fn a_block_comment_that_is_not_text_does_not_change() {
    let code = "This is the text of a comment in the code in C.";
    assert_unchanged("go", &format!("/*\n#include <stdio.h>\n// {code}\n*/\nimport \"C\"\n"));
    assert_unchanged("go", &format!("/*\n{code}\n*/\nimport \"C\"\n"));
    assert_unchanged("js", "/* eslint-disable no-console,\n   no-alert, no-eval, no-empty, no-undef */\n");
    assert_unchanged("c", "/* first_function(second_function(1, 2));\n   third_function(1); */\n");
    assert_unchanged("c", "/*\n0.9.1 - the text of the first version of it\n0.9 - other\n*/\n");
}

#[test]
fn what_an_example_in_go_has_to_print_does_not_change() {
    let printed = "// The name of the first page that it finds is here.\n// Two pages.\n";
    assert_unchanged("go", &format!("func ExampleFind() {{\n// Output:\n{printed}}}\n"));
    assert_unchanged("go", &format!("func ExampleFind() {{\n// unordered output: One page.\n{printed}}}\n"));
}

#[test]
fn code_in_c_before_the_import_of_go_does_not_change() {
    let comment_in_c = "// // Gives the first value that the caller wants.\n// int first(void);\n";
    assert_unchanged("go", &format!("package a\n\n{comment_in_c}import \"C\"\n"));
}

#[test]
fn two_sentences_without_a_full_stop_are_not_joined() {
    assert_eq!(
        wrapped("go", "// Find the zone and remove the record set\n// Maybe it can be removed\n"),
        "// Find the zone and remove the record\n// set\n// Maybe it can be removed\n"
    );
    assert_eq!(
        wrapped("go", "// It gives the same value as the one of\n// React\n"),
        "// It gives the same value as the one of\n// React\n"
    );
}

#[test]
fn the_end_of_a_line_that_is_cut_goes_with_the_next_words() {
    // It says that the author had more room, and did not use it below.
    let longest = "// This line is the longest of them all, and it is alone.\n//\n";
    let output = wrapped("go", &format!("{longest}// It checks all the numbers that are in the\n// memory.\n"));
    assert!(output.ends_with("//\n// It checks all the numbers that are in\n// the memory.\n"), "{output}");
}
