//! Extracts the embedded icon from a Windows executable as PNG bytes.
//! Windows-only; other platforms get a stub that always returns `None` so
//! the crate still builds/tests cross-platform.

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::UI::Shell::ExtractIconExW;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    fn wide_null(path: &Path) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    /// Returns raw RGBA8 pixels + (width, height) for the HBITMAP's color
    /// plane, used both for the icon's color data and its alpha/mask.
    unsafe fn bitmap_to_rgba(hbitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
        let mut bitmap = BITMAP::default();
        let size = std::mem::size_of::<BITMAP>() as i32;
        if GetObjectW(hbitmap, size, Some(&mut bitmap as *mut _ as *mut _)) == 0 {
            return None;
        }

        let width = bitmap.bmWidth;
        let height = bitmap.bmHeight.abs();

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // negative = top-down DIB, matches typical UI pixel order
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut buffer = vec![0u8; (width * height * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let scan_lines = GetDIBits(
            dc,
            hbitmap,
            0,
            height as u32,
            Some(buffer.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);

        if scan_lines == 0 {
            return None;
        }

        // Windows DIBs are BGRA; swap to RGBA for the `image` crate.
        for px in buffer.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }

        Some((width as u32, height as u32, buffer))
    }

    pub fn extract_png(exe_path: &Path) -> Option<Vec<u8>> {
        unsafe {
            let wide_path = wide_null(exe_path);
            let mut large_icon = windows::Win32::UI::WindowsAndMessaging::HICON::default();
            let extracted = ExtractIconExW(
                PCWSTR(wide_path.as_ptr()),
                0,
                Some(&mut large_icon),
                None,
                1,
            );
            if extracted == 0 || large_icon.is_invalid() {
                return None;
            }

            let mut info = ICONINFO::default();
            let got_info = GetIconInfo(large_icon, &mut info).is_ok();
            let png = if got_info {
                bitmap_to_rgba(info.hbmColor).and_then(|(w, h, mut rgba)| {
                    // Composite the AND mask as alpha where available; a
                    // fully opaque color bitmap (common for 32-bit icons)
                    // already carries real alpha in its 4th byte, so only
                    // zero it out where the mask marks transparency.
                    if let Some((mw, mh, mask)) = bitmap_to_rgba(info.hbmMask) {
                        if mw == w && mh == h {
                            for (px, maskpx) in rgba
                                .as_chunks_mut::<4>()
                                .0
                                .iter_mut()
                                .zip(mask.as_chunks::<4>().0.iter())
                            {
                                if maskpx[0] > 0 && px[3] == 0 {
                                    px[3] = 0;
                                } else if px[3] == 0 {
                                    px[3] = 255;
                                }
                            }
                        }
                    }
                    image::RgbaImage::from_raw(w, h, rgba)
                })
            } else {
                None
            };

            if !info.hbmColor.is_invalid() {
                let _ = DeleteObject(info.hbmColor);
            }
            if !info.hbmMask.is_invalid() {
                let _ = DeleteObject(info.hbmMask);
            }
            let _ = DestroyIcon(large_icon);

            let image = png?;
            let mut bytes: Vec<u8> = Vec::new();
            image::DynamicImage::ImageRgba8(image)
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    image::ImageFormat::Png,
                )
                .ok()?;
            Some(bytes)
        }
    }
}

#[cfg(windows)]
pub fn extract_png(exe_path: &std::path::Path) -> Option<Vec<u8>> {
    imp::extract_png(exe_path)
}

#[cfg(not(windows))]
pub fn extract_png(_exe_path: &std::path::Path) -> Option<Vec<u8>> {
    None
}
