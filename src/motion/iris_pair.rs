//! Miantiao's visible irises in shared poses, in original sheet pixels.
//! Each ellipse is (centre x, centre y, horizontal radius, vertical radius).
//! Leave closed lids and the hidden eye in profile untouched.
pub(super) fn eyes(name: &str, frame: usize) -> &'static [(u16, u16, u8, u8)] {
    match (name, frame) {
        ("together-greet", 0) => &[(259, 66, 8, 7), (298, 67, 8, 7)],
        ("together-greet", 1) => &[(904, 82, 6, 6)],
        ("together-greet", 2) => &[(294, 389, 6, 6)],

        ("together-play", 0) => &[(241, 236, 7, 6), (274, 236, 5, 5)],
        ("together-play", 1) => &[(886, 173, 7, 6), (918, 177, 5, 4)],
        ("together-play", 2) => &[(238, 449, 7, 5), (269, 447, 4, 4)],
        ("together-play", 3) => &[(850, 435, 7, 5), (882, 435, 4, 3)],
        ("together-play", 4) => &[(223, 774, 6, 4), (254, 773, 3, 3)],
        ("together-play", 5) => &[(847, 829, 6, 4), (881, 831, 5, 3)],
        ("together-play", 6) => &[(244, 1123, 6, 5), (273, 1123, 4, 4)],
        ("together-play", 7) => &[(834, 1000, 7, 6), (859, 994, 2, 3)],

        ("together-dinner", 0) => &[(242, 118, 7, 4), (277, 117, 5, 3)],
        ("together-dinner", 1) => &[(867, 189, 8, 5), (905, 187, 6, 3)],
        ("together-dinner", 2) => &[(253, 519, 8, 4), (293, 520, 5, 3)],
        ("together-dinner", 4) => &[(255, 749, 8, 6), (293, 744, 6, 5)],
        ("together-dinner", 7) => &[(850, 1009, 9, 7), (890, 1004, 8, 7)],

        ("together-nap", 0) => &[(248, 88, 9, 8), (289, 103, 9, 7)],
        ("together-nap", 2) => &[(233, 472, 7, 3), (279, 483, 7, 3)],

        ("together-carry", 0) => &[(258, 122, 8, 7), (296, 122, 8, 7)],
        ("together-carry", 1) => &[(864, 109, 8, 7), (903, 108, 8, 7)],
        ("together-carry", 2) => &[(261, 417, 9, 7), (300, 415, 8, 7)],
        ("together-carry", 3) => &[(876, 430, 9, 7), (914, 423, 6, 7)],
        ("together-carry", 4) => &[(281, 732, 8, 7), (314, 727, 5, 7)],
        ("together-carry", 5) => &[(901, 728, 7, 7), (926, 728, 2, 5)],
        ("together-carry", 6) => &[(253, 1048, 9, 7), (294, 1047, 8, 7)],
        ("together-carry", 7) => &[(860, 1049, 9, 7), (900, 1047, 8, 7)],

        ("together-wash", 0) => &[(242, 73, 9, 7), (283, 72, 9, 7)],
        ("together-wash", 1) => &[(841, 76, 9, 7), (883, 76, 9, 7)],
        ("together-wash", 2) => &[(259, 394, 8, 5), (300, 391, 7, 5)],
        ("together-wash", 6) => &[(245, 1013, 9, 7), (286, 1011, 8, 7)],
        _ => &[],
    }
}
