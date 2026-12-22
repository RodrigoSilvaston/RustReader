use anyhow::{anyhow, Context, Result};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintOrientation {
    Portrait,
    Landscape,
}

#[derive(Clone, Debug)]
pub struct PrintJobOptions {
    pub printer_name: String,
    pub page_range: String, // vazio = todas, ex: "1-3,5"
    pub copies: u32,
    pub orientation: PrintOrientation,
}

impl Default for PrintJobOptions {
    fn default() -> Self {
        Self {
            printer_name: String::new(),
            page_range: String::new(),
            copies: 1,
            orientation: PrintOrientation::Portrait,
        }
    }
}

pub fn parse_page_range(spec: &str, total_pages: usize) -> Vec<usize> {
    if total_pages == 0 {
        return Vec::new();
    }
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return (0..total_pages).collect();
    }
    let mut pages = Vec::new();
    for part in trimmed.split(',') {
        let p = part.trim();
        if let Some((a, b)) = p.split_once('-') {
            let start = a.trim().parse::<usize>().unwrap_or(1).max(1);
            let end = b.trim().parse::<usize>().unwrap_or(total_pages).min(total_pages);
            if start <= end {
                for idx in start..=end {
                    pages.push(idx - 1);
                }
            }
        } else if let Ok(num) = p.parse::<usize>() {
            if num >= 1 && num <= total_pages {
                pages.push(num - 1);
            }
        }
    }
    if pages.is_empty() {
        (0..total_pages).collect()
    } else {
        pages
    }
}

pub fn list_system_printers() -> Vec<String> {
    #[cfg(unix)]
    {
        use std::process::Command;
        if let Ok(out) = Command::new("lpstat").arg("-e").output() {
            if out.status.success() {
                let list: Vec<String> = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(ToString::to_string)
                    .collect();
                if !list.is_empty() {
                    return list;
                }
            }
        }
        if let Ok(out) = Command::new("lpstat").arg("-a").output() {
            if out.status.success() {
                let list: Vec<String> = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter_map(|l| l.split_whitespace().next())
                    .map(ToString::to_string)
                    .collect();
                if !list.is_empty() {
                    return list;
                }
            }
        }
        vec!["Impressora Padrão (CUPS)".to_string()]
    }

    #[cfg(windows)]
    {
        win32_list_printers()
    }
}

pub fn print_pdf(
    pdf_path: Option<&Path>,
    raw_bytes: Option<&[u8]>,
    opts: &PrintJobOptions,
) -> Result<String> {
    #[cfg(unix)]
    {
        use std::process::Command;
        let _ = raw_bytes;
        let path = pdf_path.ok_or_else(|| anyhow!("Arquivo PDF não disponível para impressão"))?;
        if !path.exists() {
            return Err(anyhow!("Arquivo PDF não encontrado para impressão"));
        }

        let mut cmd = Command::new("lp");
        if !opts.printer_name.is_empty() && opts.printer_name != "Impressora Padrão (CUPS)" {
            cmd.arg("-d").arg(&opts.printer_name);
        }
        cmd.arg("-n").arg(opts.copies.max(1).to_string());
        if !opts.page_range.trim().is_empty() {
            cmd.arg("-P").arg(opts.page_range.trim());
        }
        match opts.orientation {
            PrintOrientation::Portrait => {
                cmd.arg("-o").arg("portrait");
            }
            PrintOrientation::Landscape => {
                cmd.arg("-o").arg("landscape");
            }
        }
        cmd.arg(path);

        let output = cmd
            .output()
            .context("Não foi possível executar o comando 'lp' (CUPS)")?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("Falha ao imprimir via CUPS: {}", err.trim()));
        }
        let msg = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(if msg.is_empty() {
            "Trabalho enviado para a fila de impressão.".to_string()
        } else {
            msg
        })
    }

    #[cfg(windows)]
    {
        let owned_bytes;
        let bytes = if let Some(b) = raw_bytes {
            b
        } else if let Some(p) = pdf_path {
            owned_bytes = std::fs::read(p)
                .with_context(|| format!("Não foi possível ler {}", p.display()))?;
            &owned_bytes
        } else {
            return Err(anyhow!("Nenhum documento aberto para imprimir."));
        };
        win32_print_pdf_bytes(bytes, opts)
    }
}

#[cfg(windows)]
fn win32_list_printers() -> Vec<String> {
    use windows_sys::Win32::Graphics::Printing::{
        EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL,
        PRINTER_INFO_4W,
    };

    let mut result = Vec::new();
    let mut def_len = 0u32;
    unsafe {
        GetDefaultPrinterW(std::ptr::null_mut(), &mut def_len);
        if def_len > 0 {
            let mut buf = vec![0u16; def_len as usize];
            if GetDefaultPrinterW(buf.as_mut_ptr(), &mut def_len) != 0 {
                let s = String::from_utf16_lossy(&buf)
                    .trim_end_matches('\0')
                    .to_string();
                if !s.is_empty() {
                    result.push(s);
                }
            }
        }

        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let mut needed = 0u32;
        let mut returned = 0u32;
        EnumPrintersW(
            flags,
            std::ptr::null(),
            4,
            std::ptr::null_mut(),
            0,
            &mut needed,
            &mut returned,
        );
        if needed > 0 {
            let mut buf = vec![0u8; needed as usize];
            if EnumPrintersW(
                flags,
                std::ptr::null(),
                4,
                buf.as_mut_ptr(),
                needed,
                &mut needed,
                &mut returned,
            ) != 0
            {
                let infos = std::slice::from_raw_parts(
                    buf.as_ptr() as *const PRINTER_INFO_4W,
                    returned as usize,
                );
                for info in infos {
                    if !info.pPrinterName.is_null() {
                        let mut len = 0usize;
                        while *info.pPrinterName.add(len) != 0 {
                            len += 1;
                        }
                        let name = String::from_utf16_lossy(std::slice::from_raw_parts(
                            info.pPrinterName,
                            len,
                        ));
                        if !name.is_empty() && !result.contains(&name) {
                            result.push(name);
                        }
                    }
                }
            }
        }
    }

    if result.is_empty() {
        vec!["Impressora Padrão do Windows".to_string()]
    } else {
        result
    }
}

#[cfg(windows)]
fn win32_print_pdf_bytes(bytes: &[u8], opts: &PrintJobOptions) -> Result<String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
    use std::sync::Arc;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateDCW, DeleteDC, GetDeviceCaps, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HORZRES, SRCCOPY, VERTRES,
    };
    use windows_sys::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};

    let printer_name = if opts.printer_name.is_empty()
        || opts.printer_name == "Impressora Padrão do Windows"
    {
        win32_list_printers()
            .into_iter()
            .next()
            .unwrap_or_default()
    } else {
        opts.printer_name.clone()
    };

    if printer_name.is_empty() || printer_name == "Impressora Padrão do Windows" {
        return Err(anyhow!("Nenhuma impressora instalada encontrada neste Windows."));
    }

    let pdf = Pdf::new(Arc::new(bytes.to_vec()))
        .map_err(|e| anyhow!("Erro ao ler PDF para impressão: {:?}", e))?;
    let total_pages = pdf.pages().len();
    let target_pages = parse_page_range(&opts.page_range, total_pages);
    if target_pages.is_empty() {
        return Err(anyhow!("Nenhuma página selecionada para impressão."));
    }

    let driver: Vec<u16> = "WINSPOOL\0".encode_utf16().collect();
    let device: Vec<u16> = printer_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let doc_name: Vec<u16> = "RustReader Document\0".encode_utf16().collect();

    unsafe {
        let hdc = CreateDCW(
            driver.as_ptr(),
            device.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
        );
        if hdc.is_null() {
            return Err(anyhow!(
                "Não foi possível abrir o dispositivo de impressão '{}'",
                printer_name
            ));
        }

        let di = DOCINFOW {
            cbSize: std::mem::size_of::<DOCINFOW>() as i32,
            lpszDocName: doc_name.as_ptr(),
            lpszOutput: std::ptr::null(),
            lpszDatatype: std::ptr::null(),
            fwType: 0,
        };

        if StartDocW(hdc, &di) <= 0 {
            DeleteDC(hdc);
            return Err(anyhow!("Falha ao iniciar documento na impressora '{}'", printer_name));
        }

        let phys_w = GetDeviceCaps(hdc, HORZRES as i32).max(1);
        let phys_h = GetDeviceCaps(hdc, VERTRES as i32).max(1);

        let copies = opts.copies.max(1);
        for _copy in 0..copies {
            for &p_idx in &target_pages {
                let Some(page) = pdf.pages().get(p_idx) else {
                    continue;
                };
                if StartPage(hdc) <= 0 {
                    continue;
                }

                let pixmap = render(
                    page,
                    &RenderCache::new(),
                    &InterpreterSettings::default(),
                    &RenderSettings::default(),
                    &PixmapSettings {
                        x_scale: 2.5,
                        y_scale: 2.5,
                        ..Default::default()
                    },
                );

                let src_w = pixmap.width() as i32;
                let src_h = pixmap.height() as i32;
                let rgba = pixmap.data_as_u8_slice();

                // Convert RGBA -> BGRA bottom-up/top-down DIB for Win32 GDI
                let mut bgra = vec![0u8; rgba.len()];
                for (src, dst) in rgba.chunks_exact(4).zip(bgra.chunks_exact_mut(4)) {
                    dst[0] = src[2];
                    dst[1] = src[1];
                    dst[2] = src[0];
                    dst[3] = 255;
                }

                let (dest_w, dest_h) = match opts.orientation {
                    PrintOrientation::Portrait => {
                        let scale = (phys_w as f32 / src_w as f32).min(phys_h as f32 / src_h as f32);
                        ((src_w as f32 * scale) as i32, (src_h as f32 * scale) as i32)
                    }
                    PrintOrientation::Landscape => {
                        let scale = (phys_w as f32 / src_w as f32).min(phys_h as f32 / src_h as f32) * 0.95;
                        ((src_w as f32 * scale) as i32, (src_h as f32 * scale) as i32)
                    }
                };
                let dx = (phys_w - dest_w) / 2;
                let dy = (phys_h - dest_h) / 2;

                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: src_w,
                        biHeight: -src_h, // top-down
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        biSizeImage: 0,
                        biXPelsPerMeter: 0,
                        biYPelsPerMeter: 0,
                        biClrUsed: 0,
                        biClrImportant: 0,
                    },
                    bmiColors: [Default::default()],
                };

                StretchDIBits(
                    hdc,
                    dx,
                    dy,
                    dest_w,
                    dest_h,
                    0,
                    0,
                    src_w,
                    src_h,
                    bgra.as_ptr() as *const core::ffi::c_void,
                    &bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );

                EndPage(hdc);
            }
        }

        EndDoc(hdc);
        DeleteDC(hdc);
    }

    Ok(format!("Enviado para a impressora '{}' ({} página(s)).", printer_name, target_pages.len()))
}
