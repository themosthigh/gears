use super::*;

#[test]
fn colours() {
    for ok in ["#fff", "#A1b2C3", "#a1b2c3d4", "red", "transparent", "rgb(1, 2, 3)", "RGBA(0,0,0,0.5)"] {
        assert!(is_color(ok), "{ok}");
    }
    for bad in [
        "", "#ggg", "#12345", "red;background:url(x)", "url(http://x)", "rgb(1,2,3", "rgb(a,b,c)", "red\"", "var(--x)",
        "expression(1)", "rgb(1,2)", "red blue",
    ] {
        assert!(!is_color(bad), "{bad}");
    }
}

#[test]
fn font_families() {
    assert!(is_font_family("Arial, Helvetica, sans-serif", false));
    assert!(is_font_family("\"Times New Roman\", serif", true));
    assert!(!is_font_family("\"Times New Roman\"", false));
    assert!(!is_font_family("'Times", true));
    for bad in ["", "a;b", "a{b}", "url(x)", "a\\b", "Arial'; alert(1); '", "a,", "<b>"] {
        assert!(!is_font_family(bad, true), "{bad}");
    }
}

#[test]
fn sizes_and_lengths() {
    for ok in ["12px", "1.5em", "large", "40", "100%"] {
        assert!(is_font_size(ok), "{ok}");
    }
    for bad in ["", "-1px", "1e3px", "12px;x", "calc(1px)", "1.2.3px", "12vw", "url(x)"] {
        assert!(!is_font_size(bad), "{bad}");
    }
    assert!(is_length("40px") && !is_length("auto"));
}

#[test]
fn alignment() {
    assert!(is_text_align("Center") && !is_text_align("center; x"));
}
