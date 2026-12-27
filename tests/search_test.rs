//! Tests for pure search and replace logic (`regex-lite`), match capping,
//! wrap-around navigation, and UTF-8 safety.

use lite_editor::core::search::{
    MAX_MATCHES, SearchOptions, find_all, find_next_index, find_prev_index, line_col_to_byte,
    replace_all, replace_one,
};

fn plain(query: &str) -> SearchOptions {
    SearchOptions {
        query: query.into(),
        match_case: false,
        whole_word: false,
        use_regex: false,
    }
}

#[test]
fn plain_case_insensitive_and_sensitive() {
    let text = "Foo bar foo\nFOO baz\n";

    let res = find_all(text, &plain("foo")).unwrap();
    assert_eq!(res.matches.len(), 3);
    assert!(!res.truncated);
    assert_eq!(res.count_label(Some(1)), "2 of 3");
    assert_eq!(res.matches[0].start_line, 0);
    assert_eq!(res.matches[0].start_col, 0);
    assert_eq!(res.matches[1].start_col, 8);
    assert_eq!(res.matches[2].start_line, 1);

    let mut sensitive = plain("foo");
    sensitive.match_case = true;
    let res = find_all(text, &sensitive).unwrap();
    assert_eq!(res.matches.len(), 1);
    assert_eq!(res.matches[0].start_col, 8);
}

#[test]
fn whole_word_and_regex_modes() {
    let text = "cat scatter cat_dog cat\nfoo123 bar456\n";

    let mut ww = plain("cat");
    ww.whole_word = true;
    let res = find_all(text, &ww).unwrap();
    assert_eq!(res.matches.len(), 2);

    let rx = SearchOptions {
        query: r"([a-z]+)(\d+)".into(),
        match_case: true,
        whole_word: false,
        use_regex: true,
    };
    let res = find_all(text, &rx).unwrap();
    assert_eq!(res.matches.len(), 2);
    assert_eq!(res.matches[0].start_line, 1);
    assert_eq!(res.matches[0].start_col, 0);
    assert_eq!(res.matches[0].end_col, 6);

    // Invalid regex returns a clean error.
    let bad = SearchOptions {
        query: "[unclosed".into(),
        use_regex: true,
        ..Default::default()
    };
    assert!(find_all(text, &bad).is_err());
}

#[test]
fn plain_escapes_regex_metacharacters() {
    let text = "price is $10.00 (USD) and 10000\n";
    let res = find_all(text, &plain("$10.00 (USD)")).unwrap();
    assert_eq!(res.matches.len(), 1);
    assert_eq!(
        &text[res.matches[0].start_byte..res.matches[0].end_byte],
        "$10.00 (USD)"
    );
}

#[test]
fn utf8_offsets_and_line_col_conversion() {
    let text = "héllo 世界\ncafé world\n";
    let res = find_all(text, &plain("世界")).unwrap();
    assert_eq!(res.matches.len(), 1);
    let m = res.matches[0];
    assert_eq!(m.start_line, 0);
    assert_eq!(&text[m.start_byte..m.end_byte], "世界");
    assert_eq!(
        line_col_to_byte(text, m.start_line, m.start_col),
        m.start_byte
    );

    // Non-char-boundary byte column snaps safely backward.
    let snapped = line_col_to_byte(text, 0, 2); // mid 'é'
    assert!(text.is_char_boundary(snapped));
}

#[test]
fn wrap_around_next_and_prev() {
    let text = "a b a c a";
    let res = find_all(text, &plain("a")).unwrap();
    assert_eq!(res.matches.len(), 3);

    assert_eq!(find_next_index(&res.matches, 0), Some(0));
    assert_eq!(find_next_index(&res.matches, 1), Some(1));
    assert_eq!(find_next_index(&res.matches, 9), Some(0)); // wraps to start

    assert_eq!(find_prev_index(&res.matches, 0), Some(2)); // wraps to end
    assert_eq!(find_prev_index(&res.matches, 5), Some(1));
    assert_eq!(find_prev_index(&res.matches, 99), Some(2));
}

#[test]
fn caps_stored_matches_and_replace_all_processes_everything() {
    let total = MAX_MATCHES + 250;
    let text = "foo\n".repeat(total);
    let opts = plain("foo");

    let res = find_all(&text, &opts).unwrap();
    assert_eq!(res.matches.len(), MAX_MATCHES);
    assert!(res.truncated);
    assert_eq!(res.count_label(Some(0)), "1 of 10,000+");

    // Replace All replaces ALL matches even beyond MAX_MATCHES.
    let (replaced, count) = replace_all(&text, &opts, "bar").unwrap();
    assert_eq!(count, total);
    assert!(!replaced.contains("foo"));
    assert_eq!(replaced.matches("bar").count(), total);
}

#[test]
fn replace_one_literal_and_regex_capture_groups() {
    let text = "item_1 item_2";
    let opts = plain("item_1");
    let res = find_all(text, &opts).unwrap();
    let (out, end) = replace_one(text, &res.matches[0], "$1_literal", &opts).unwrap();
    assert_eq!(out, "$1_literal item_2");
    assert_eq!(end, "$1_literal".len());

    let rx = SearchOptions {
        query: r"item_(\d+)".into(),
        use_regex: true,
        ..Default::default()
    };
    let (out, count) = replace_all(text, &rx, "#$1").unwrap();
    assert_eq!(count, 2);
    assert_eq!(out, "#1 #2");
}
