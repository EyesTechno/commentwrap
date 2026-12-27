//! What happens to the docstrings of Python, at 40 columns.

mod common;

use common::{assert_unchanged, wrapped};

/// A function with this docstring.
fn function(docstring: &str) -> String {
    format!("def a():\n    \"\"\"{docstring}\"\"\"\n    return 1\n")
}

fn assert_docstring(old: &str, new: &str) {
    assert_eq!(wrapped("python", &function(old)), function(new));
}

fn assert_same(docstring: &str) {
    assert_docstring(docstring, docstring);
}

#[test]
fn text_is_wrapped_and_the_first_line_is_not() {
    assert_docstring(
        "Gives the first value that the caller asked for.\n\n    It is slow, because it reads all the files.\n    ",
        "Gives the first value that the caller asked for.\n\n    It is slow, because it reads all the\n    files.\n    ",
    );
    assert_same("\n    Gives the first value that the caller asked for.\n    ");
}

#[test]
fn text_can_start_with_a_role_of_sphinx() {
    assert_docstring(
        "Short.\n\n    :class:`Page` reads the files of the folder.\n    ",
        "Short.\n\n    :class:`Page` reads the files of the\n    folder.\n    ",
    );
    assert_docstring(
        "Short.\n\n    It gives all the files and folders to\n    :class:`Page` in order.\n    ",
        "Short.\n\n    It gives all the files and folders\n    to :class:`Page` in order.\n    ",
    );
}

#[test]
fn a_first_line_that_goes_on_in_the_next_one_is_wrapped() {
    assert_docstring(
        "Gives the first value that the caller\n    asked for.",
        "Gives the first value that the\n    caller asked for.",
    );
}

#[test]
fn the_quotes_have_to_fit_after_the_last_word() {
    assert_docstring(
        "Short.\n\n    This is the text with one long end.",
        "Short.\n\n    This is the text with one long\n    end.",
    );
}

#[test]
fn arguments_keep_their_indentation() {
    assert_docstring(
        "Short.\n\n    Args:\n        name (str): The name of the page.\n        b: The other one.\n    ",
        "Short.\n\n    Args:\n        name (str): The name of the\n            page.\n        b: The other one.\n    ",
    );
    assert_docstring(
        "Short.\n\n    :param name: the name of the web page here\n    :type name: str or None or a function of it\n    ",
        "Short.\n\n    :param name: the name of the web\n        page here\n    :type name: str or None or a function of it\n    ",
    );
}

#[test]
fn the_second_line_of_an_argument_is_like_the_others() {
    assert_docstring(
        "Short.\n\n    :param a: the first\n              one\n    :param bcd: the name of the web page here\n    ",
        "Short.\n\n    :param a: the first\n              one\n    :param bcd: the name of the web page\n                here\n    ",
    );
}

#[test]
fn sections_of_numpy_keep_the_line_with_the_type() {
    let title = "Short.\n\n    Parameters\n    ----------\n    name : {'one', 'two', 'three', 'four'}";
    assert_docstring(
        &format!("{title}\n        The name of the page that we read.\n    "),
        &format!("{title}\n        The name of the page that we\n        read.\n    "),
    );
}

#[test]
fn parts_that_depend_on_their_layout_do_not_change() {
    let parts = [
        ">>> first_function(1)\n    this is what the function prints here",
        "Use it so::\n\n        the text of an example that is long",
        ".. note:: this is the text of a long note\n       that goes on in the next line of it",
        "Example:\n        the text of an example that is long",
        "\\b\n    this is a text that Click must not wrap",
        "=====  =====\n    one    the text of a table that is long\n    =====  =====",
        "a term that is defined below, and is long\n        its definition",
        "expression : expression PLUS term of it",
    ];
    for part in parts {
        assert_same(&format!("Short.\n\n    {part}\n    "));
    }
    assert_same(
        "Short.\n\n    Usage:\n        program [options]\n\n    A text that docopt reads, and it is long.\n    ",
    );
}

#[test]
fn a_text_with_escapes_stays_unless_the_string_is_raw() {
    let text = "Short.\n\n    The end of a line is \\n in all the files.\n    ";
    assert_same(text);
    let raw = |text: &str| function(text).replacen("\"\"\"", "r\"\"\"", 1);
    let new = "Short.\n\n    The end of a line is \\n in all the\n    files.\n    ";
    assert_eq!(wrapped("python", &raw(text)), raw(new));
}

#[test]
fn other_strings_do_not_change() {
    let string = "\"\"\"Short.\n\n    This is the text of a string of the program.\n    \"\"\"\n";
    assert_unchanged("python", &format!("def a():\n    b = {string}"));
    assert_unchanged("python", &format!("def a():\n    b()\n    {string}"));
    assert_unchanged("python", &format!("def a():\n    f{string}"));
}
