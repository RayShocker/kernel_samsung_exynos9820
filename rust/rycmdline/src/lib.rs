// SPDX-License-Identifier: GPL-2.0
#![cfg_attr(not(test), no_std)]

use core::ffi::{c_char, c_int, CStr};

pub fn replace_flag(buf: &mut [u8], flag: &[u8], val: &[u8]) -> bool {
    let size = buf.len();
    if flag.is_empty() {
        return false;
    }
    let len = match buf.iter().position(|&c| c == 0) {
        Some(n) => n,
        None => return false,
    };
    let start = match find(&buf[..len], flag) {
        Some(i) => i,
        None => return false,
    };
    let end = match buf[start..len].iter().position(|&c| c == b' ') {
        Some(i) => start + i + 1,
        None => len,
    };
    let kept = len - (end - start);
    let new_len = kept + 1 + flag.len() + val.len();
    if new_len >= size {
        return false;
    }
    buf.copy_within(end..len, start);
    buf[kept] = b' ';
    buf[kept + 1..kept + 1 + flag.len()].copy_from_slice(flag);
    buf[kept + 1 + flag.len()..new_len].copy_from_slice(val);
    buf[new_len..].fill(0);
    true
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// # Safety
/// `buf` points to `size` writable bytes; `flag` and `val` are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn rycmdline_replace_flag(
    buf: *mut c_char,
    size: usize,
    flag: *const c_char,
    val: *const c_char,
) -> c_int {
    if buf.is_null() || flag.is_null() || val.is_null() || size == 0 {
        return 0;
    }
    let buf = unsafe { core::slice::from_raw_parts_mut(buf.cast::<u8>(), size) };
    let flag = unsafe { CStr::from_ptr(flag) }.to_bytes();
    let val = unsafe { CStr::from_ptr(val) }.to_bytes();
    replace_flag(buf, flag, val) as c_int
}

#[cfg(not(test))]
#[panic_handler]
fn on_panic(_: &core::panic::PanicInfo) -> ! {
    extern "C" {
        fn panic(fmt: *const c_char, ...) -> !;
    }
    unsafe { panic(c"rycmdline: Rust panic\n".as_ptr()) }
}

#[cfg(test)]
mod tests {
    use super::replace_flag;

    fn run(input: &str, size: usize, flag: &str, val: &str) -> (bool, Vec<u8>) {
        let mut buf = vec![0u8; size];
        buf[..input.len()].copy_from_slice(input.as_bytes());
        let ok = replace_flag(&mut buf, flag.as_bytes(), val.as_bytes());
        (ok, buf)
    }

    fn text(buf: &[u8]) -> &str {
        std::str::from_utf8(&buf[..buf.iter().position(|&c| c == 0).unwrap()]).unwrap()
    }

    #[test]
    fn middle_token_moves_to_end() {
        let (ok, b) = run("a=1 f=orange b=2 ", 64, "f=", "green");
        assert!(ok);
        assert_eq!(text(&b), "a=1 b=2  f=green");
        assert!(b[text(&b).len()..].iter().all(|&c| c == 0));
    }

    #[test]
    fn absent_flag_unchanged() {
        let (ok, b) = run("a=1 b=2 ", 64, "f=", "x");
        assert!(!ok);
        assert_eq!(text(&b), "a=1 b=2 ");
    }

    #[test]
    fn last_token_without_space() {
        let (ok, b) = run("a=1 f=orange", 64, "f=", "green");
        assert!(ok);
        assert_eq!(text(&b), "a=1  f=green");
    }

    #[test]
    fn only_first_instance() {
        let (ok, b) = run("f=1 a=2 f=3 ", 64, "f=", "9");
        assert!(ok);
        assert_eq!(text(&b), "a=2 f=3  f=9");
    }

    #[test]
    fn substring_match_like_c() {
        let (ok, b) = run("xf=1 b=2 ", 64, "f=", "9");
        assert!(ok);
        assert_eq!(text(&b), "xb=2  f=9");
    }

    #[test]
    fn exact_fit_and_no_room() {
        let (ok, b) = run("a=1 f=x ", 10, "f=", "yy");
        assert!(ok);
        assert_eq!(text(&b), "a=1  f=yy");
        let (ok, b) = run("a=1 f=x ", 9, "f=", "yy");
        assert!(!ok);
        assert_eq!(text(&b), "a=1 f=x ");
    }

    #[test]
    fn rejects_bad_input() {
        let mut no_nul = *b"a=1 f=x";
        assert!(!replace_flag(&mut no_nul, b"f=", b"y"));
        let (ok, _) = run("a=1 ", 16, "", "y");
        assert!(!ok);
    }

    fn remove_all(s: &mut Vec<u8>, flag: &[u8]) {
        while let Some(i) = s.windows(flag.len()).position(|w| w == flag) {
            match s[i..].iter().position(|&c| c == b' ') {
                Some(e) => {
                    s.drain(i..i + e + 1);
                }
                None => s.truncate(i.saturating_sub(1)),
            }
        }
    }

    #[test]
    fn golden_phone() {
        let dir = match std::env::var("RYCMDLINE_GOLDEN_DIR") {
            Ok(d) => d,
            Err(_) => {
                eprintln!("golden: RYCMDLINE_GOLDEN_DIR not set, skipped");
                return;
            }
        };
        let boot = std::fs::read(format!("{dir}/bootargs.bin")).unwrap();
        let boot = &boot[..boot.iter().position(|&c| c == 0).unwrap_or(boot.len())];
        let want = std::fs::read(format!("{dir}/proc_cmdline_root.bin")).unwrap();
        let want = want.strip_suffix(b"\n").unwrap();
        let mut line =
            b"exynos9820_cpu_oc=3016000 exynos9820_cluster_oc=1 exynos9820_gpu_oc=806000 ".to_vec();
        line.extend_from_slice(boot);
        remove_all(&mut line, b"skip_initramfs");
        let mut buf = vec![0u8; 4096];
        buf[..line.len()].copy_from_slice(&line);
        for (f, v) in [
            ("androidboot.verifiedbootstate=", "green"),
            ("androidboot.warranty_bit=", "0"),
            ("androidboot.fmp_config=", "1"),
            ("androidboot.em.status=", "0x0"),
        ] {
            assert!(replace_flag(&mut buf, f.as_bytes(), v.as_bytes()), "{f}");
        }
        let got = &buf[..buf.iter().position(|&c| c == 0).unwrap()];
        assert_eq!(got.len(), want.len());
        assert!(got == want, "golden content differs");
        eprintln!("golden: {} bytes identical", got.len());
    }
}
