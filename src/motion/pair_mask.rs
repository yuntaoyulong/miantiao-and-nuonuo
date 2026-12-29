//! Nuonuo stands on the right in these sheets. Trace the contact line in the
//! original sheet coordinates so trimming or scaling a pose cannot move it.

/// Interpolate the x coordinate at scanline y. Each knot is (y, x).
fn edge(y: u32, knots: &[(u32, u32)]) -> f32 {
    let (mut py, mut px) = knots[0];
    if y <= py {
        return px as f32;
    }
    for &(ny, nx) in &knots[1..] {
        if y <= ny {
            let t = (y - py) as f32 / (ny - py) as f32;
            return px as f32 + (nx as f32 - px as f32) * t;
        }
        (py, px) = (ny, nx);
    }
    px as f32
}

/// In the cuddling poses one scanline can cross the kitten's paw, Miantiao's
/// forehead and the kitten's cheek. Keep the projecting paw or chin separate.
fn nap(frame: usize, x: f32, y: u32) -> f32 {
    let body = match frame {
        0 => edge(
            y,
            &[(59, 341), (91, 314), (161, 319), (231, 311), (323, 312)],
        ),
        1 => edge(
            y,
            &[
                (144, 960),
                (155, 982),
                (169, 1011),
                (187, 1032),
                (189, 1060),
                (221, 1043),
                (266, 1035),
                (329, 1018),
            ],
        ),
        2 => edge(
            y,
            &[(420, 311), (430, 320), (470, 311), (538, 324), (607, 313)],
        ),
        3 => edge(
            y,
            &[
                (507, 997),
                (511, 1052),
                (545, 1035),
                (575, 1040),
                (610, 1075),
                (626, 1024),
            ],
        ),
        4 => edge(
            y,
            &[
                (751, 273),
                (771, 308),
                (791, 335),
                (792, 444),
                (819, 429),
                (849, 433),
                (864, 454),
                (889, 427),
            ],
        ),
        5 => edge(y, &[(735, 906), (809, 951), (852, 970), (889, 956)]),
        6 => edge(
            y,
            &[
                (1016, 254),
                (1036, 304),
                (1062, 330),
                (1107, 381),
                (1147, 371),
                (1180, 316),
                (1229, 345),
            ],
        ),
        7 => edge(
            y,
            &[
                (1018, 867),
                (1038, 914),
                (1064, 942),
                (1105, 992),
                (1156, 983),
                (1182, 937),
                (1236, 959),
            ],
        ),
        _ => unreachable!(),
    };
    let (left, right) = match frame {
        3 if y <= 519 => (
            edge(y, &[(465, 886), (484, 877), (513, 914), (519, 933)]),
            edge(y, &[(506, 1010), (512, 954), (519, 933)]),
        ),
        4 if y <= 817 => (
            edge(
                y,
                &[(722, 301), (735, 241), (760, 218), (795, 200), (817, 222)],
            ),
            edge(
                y,
                &[(749, 315), (759, 264), (784, 249), (807, 240), (817, 222)],
            ),
        ),
        6 if y <= 1059 => (
            edge(
                y,
                &[
                    (962, 321),
                    (986, 249),
                    (1018, 215),
                    (1039, 208),
                    (1059, 230),
                ],
            ),
            edge(y, &[(1015, 295), (1039, 259), (1052, 248), (1059, 230)]),
        ),
        7 if y <= 1060 => (
            edge(
                y,
                &[
                    (965, 945),
                    (989, 871),
                    (1014, 839),
                    (1037, 824),
                    (1060, 846),
                ],
            ),
            edge(y, &[(1017, 910), (1038, 872), (1053, 853), (1060, 846)]),
        ),
        _ => return x - body,
    };
    (x - left).min((x - body).max(right - x))
}

pub(super) fn weight(name: &str, frame: usize, x: u32, y: u32) -> f32 {
    if frame >= 8 {
        return 0.0;
    }
    let x = x as f32;
    let distance = match name {
        "together-wash" => x - [349., 963., 352., 971., 353., 962., 351., 973.][frame],
        "together-carry" => {
            x - match frame {
                2 => edge(y, &[(432, 355), (458, 342), (489, 340), (511, 352)]),
                3 => edge(y, &[(428, 960), (452, 940), (482, 933), (511, 957)]),
                _ => [350., 961., 0., 0., 343., 947., 352., 958.][frame],
            }
        }
        "together-play" => {
            x - match frame {
                4 => edge(y, &[(791, 306), (858, 263)]),
                7 => edge(y, &[(985, 941), (1003, 927), (1019, 928), (1070, 950)]),
                _ => [343., 974., 320., 930., 0., 964., 323., 0.][frame],
            }
        }
        "together-greet" => {
            x - match frame {
                0 => 350.,
                1 => 963.,
                2 => edge(y, &[(416, 330), (503, 342)]),
                3 => edge(y, &[(422, 949), (509, 968)]),
                4 => edge(y, &[(674, 330), (710, 319), (751, 322), (813, 349)]),
                5 => edge(
                    y,
                    &[(699, 919), (731, 960), (813, 963), (857, 958), (901, 967)],
                ),
                6 => edge(y, &[(1017, 349), (1045, 329), (1075, 336), (1115, 358)]),
                _ => edge(y, &[(1018, 957), (1056, 944), (1107, 961), (1213, 968)]),
            }
        }
        // Follow the right rim of the bowl below each lowered muzzle.
        "together-dinner" => {
            x - match frame {
                0 => edge(y, &[(165, 332), (244, 376), (283, 395)]),
                1 => edge(y, &[(182, 951), (244, 1004), (283, 1022)]),
                2 => edge(y, &[(494, 336), (548, 381), (583, 396)]),
                3 => edge(
                    y,
                    &[(537, 949), (554, 956), (566, 980), (569, 1015), (593, 1022)],
                ),
                4 => edge(y, &[(835, 320), (867, 353), (871, 388), (897, 396)]),
                5 => edge(
                    y,
                    &[(780, 958), (849, 950), (870, 978), (874, 1015), (896, 1022)],
                ),
                6 => edge(y, &[(1060, 337), (1169, 380), (1212, 396)]),
                _ => edge(y, &[(1101, 960), (1169, 1003), (1212, 1022)]),
            }
        }
        "together-nap" => nap(frame, x, y),
        _ => return 0.0,
    };
    // Feather the seam over eight source pixels, under one pixel at cursor size.
    let t = (0.5 + distance / 8.0).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::weight;

    #[test]
    fn paw_and_cheek_straddle_miantiaos_head() {
        for (frame, y, paw, forehead, cheek) in [
            (4, 800, 220, 280, 520),
            (6, 1043, 230, 282, 390),
            (7, 1043, 846, 890, 1010),
        ] {
            let sample = |x| weight("together-nap", frame, x, y);
            assert_eq!([sample(paw), sample(forehead), sample(cheek)], [1., 0., 1.]);
        }
    }

    #[test]
    fn keep_the_bowl_and_the_other_high_five_paw_clear() {
        assert_eq!(weight("together-dinner", 3, 975, 578), 0.);
        assert_eq!(weight("together-dinner", 3, 1030, 578), 1.);
        assert_eq!(weight("together-play", 7, 913, 1005), 0.);
        assert_eq!(weight("together-play", 7, 942, 1005), 1.);
    }
}
