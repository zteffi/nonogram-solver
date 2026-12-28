use nonogram_ffi::{Page, PageVerdict, PhotoError, check_photo, without_metadata};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

fn partly_solved(name: &str) -> Vec<u8> {
    std::fs::read(format!("{FIXTURES}/partly-solved/{name}.jpg")).expect("fixture photo")
}

#[test]
fn a_photo_gets_the_facades_verdict_caption_and_overlay() {
    let bytes = partly_solved("booklet-puzzle-03");
    let expected = nonogram::check_photo(&bytes).expect("the facade checks the photo");

    let check = check_photo(bytes).expect("checks the photo");

    assert_eq!(check.verdict, PageVerdict::from(expected.verdict));
    assert_eq!(check.caption, expected.caption);
    assert_eq!(check.overlay, expected.overlay);
}

#[test]
fn bytes_that_arent_a_photo_give_an_image_decode_error() {
    let error = check_photo(b"not a photo".to_vec()).expect_err("isn't a photo");

    assert!(
        matches!(&error, PhotoError::ImageDecode { message } if !message.is_empty()),
        "{error:?}"
    );
}

#[test]
fn a_page_gives_the_facades_checks() {
    let bytes = partly_solved("booklet-puzzle-03");
    let mut expected = nonogram::Page::check(&bytes).unwrap();
    let page = Page::new(bytes).expect("checks the photo");

    assert_eq!(
        page.current().verdict,
        PageVerdict::from(expected.current().verdict.clone())
    );
    let next = page.next_hint().expect("next hint");
    assert_eq!(
        next.verdict,
        PageVerdict::from(expected.next_hint().unwrap().verdict.clone())
    );
    assert_eq!(next.overlay, expected.current().overlay);
}

#[test]
fn solving_a_page_gives_the_facades_solution() {
    let bytes = partly_solved("booklet-puzzle-03");
    let mut expected = nonogram::Page::check(&bytes).unwrap();
    let page = Page::new(bytes).expect("checks the photo");

    let solved = page.solve().expect("solves the page");

    let expected = expected.solve().unwrap();
    assert_eq!(solved.verdict, PageVerdict::Solution { wrong: Vec::new() });
    assert_eq!(solved.caption, expected.caption);
    assert!(solved.overlay == expected.overlay, "the overlays differ");
}

#[test]
fn a_photo_without_metadata_gets_the_same_check() {
    let bytes = partly_solved("booklet-puzzle-03");
    let before = check_photo(bytes.clone()).unwrap();

    let stripped = without_metadata(bytes).expect("removes the metadata");

    assert!(
        check_photo(stripped).unwrap() == before,
        "the checks differ"
    );
}

#[test]
fn metadata_cant_be_removed_from_bytes_that_arent_a_photo() {
    let error = without_metadata(b"not a photo".to_vec()).expect_err("isn't a photo");

    assert!(matches!(error, PhotoError::ImageDecode { .. }), "{error:?}");
}
