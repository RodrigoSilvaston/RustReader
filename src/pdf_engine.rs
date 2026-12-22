use crate::annotations::{write_annotations_to_pdf, Annotation};
use anyhow::{anyhow, Context, Result};
use eframe::egui::ColorImage;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
use lopdf::{Document, Object};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct OutlineItem {
    pub title: String,
    pub page_index: Option<usize>,
    pub depth: usize,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub page_index: usize,
    pub snippet: String,
}

pub struct PdfDocumentState {
    pub path: Option<PathBuf>,
    pub raw_bytes: Arc<Vec<u8>>,
    pub hayro_pdf: Pdf,
    pub lopdf_doc: Document,
    pub page_count: usize,
    pub page_rotations: Vec<u16>,
    pub page_texts: Vec<String>,
    pub outline: Vec<OutlineItem>,
    pub annotations: Vec<Annotation>,
    pub next_annot_id: u64,
    pub dirty: bool,
    /// Cache: (page_index, scale_bucket_percent, rotation_deg) -> ColorImage
    render_cache: HashMap<(usize, u32, u16), ColorImage>,
    /// Thumbnail cache: page_index -> ColorImage
    thumb_cache: HashMap<usize, ColorImage>,
}

impl PdfDocumentState {
    pub fn open_file(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path)
            .with_context(|| format!("Não foi possível ler o arquivo {}", path.display()))?;
        Self::from_bytes(Some(path.to_path_buf()), bytes)
    }

    pub fn from_bytes(path: Option<PathBuf>, bytes: Vec<u8>) -> Result<Self> {
        let raw_arc = Arc::new(bytes);
        let hayro_pdf = Pdf::new(Arc::clone(&raw_arc))
            .map_err(|e| anyhow!("Falha ao interpretar PDF (hayro): {:?}", e))?;
        let lopdf_doc = Document::load_mem(&raw_arc)
            .map_err(|e| anyhow!("Falha ao carregar estrutura PDF (lopdf): {}", e))?;

        let page_count = hayro_pdf.pages().len().max(1);
        let mut page_texts = Vec::with_capacity(page_count);
        for page_num in 1..=page_count as u32 {
            let txt = lopdf_doc.extract_text(&[page_num]).unwrap_or_default();
            page_texts.push(txt);
        }

        let outline = extract_outline(&lopdf_doc);

        Ok(Self {
            path,
            raw_bytes: raw_arc,
            hayro_pdf,
            lopdf_doc,
            page_count,
            page_rotations: vec![0; page_count],
            page_texts,
            outline,
            annotations: Vec::new(),
            next_annot_id: 1,
            dirty: false,
            render_cache: HashMap::new(),
            thumb_cache: HashMap::new(),
        })
    }

    pub fn display_name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Documento sem título.pdf".to_string())
    }

    pub fn page_base_size(&self, page_index: usize) -> (f32, f32) {
        let pages = self.hayro_pdf.pages();
        if let Some(page) = pages.get(page_index) {
            let (w, h) = page.render_dimensions();
            let rot = self.page_rotations.get(page_index).copied().unwrap_or(0);
            if rot % 180 == 90 {
                (h.max(100.0), w.max(100.0))
            } else {
                (w.max(100.0), h.max(100.0))
            }
        } else {
            (595.0, 842.0)
        }
    }

    pub fn rotate_page(&mut self, page_index: usize, delta_deg: i32) {
        if let Some(rot) = self.page_rotations.get_mut(page_index) {
            let new_rot = ((*rot as i32 + delta_deg).rem_euclid(360)) as u16;
            *rot = new_rot;
            self.dirty = true;
            // Persist rotation in lopdf page dict if possible
            let pages: Vec<(u32, lopdf::ObjectId)> = self.lopdf_doc.get_pages().into_iter().collect();
            if let Some(&(_, pid)) = pages.get(page_index) {
                if let Ok(dict) = self.lopdf_doc.get_object_mut(pid).and_then(Object::as_dict_mut) {
                    dict.set("Rotate", Object::Integer(new_rot as i64));
                }
            }
        }
    }

    pub fn render_page_image(&mut self, page_index: usize, scale: f32) -> Option<&ColorImage> {
        let rot = self.page_rotations.get(page_index).copied().unwrap_or(0);
        let scale_clamped = scale.clamp(0.25, 4.0);
        let bucket = (scale_clamped * 100.0).round() as u32;
        let key = (page_index, bucket, rot);

        if !self.render_cache.contains_key(&key) {
            let pages = self.hayro_pdf.pages();
            let page = pages.get(page_index)?;
            let pixmap_settings = PixmapSettings {
                x_scale: scale_clamped,
                y_scale: scale_clamped,
                ..Default::default()
            };
            let cache = RenderCache::new();
            let pixmap = render(
                page,
                &cache,
                &InterpreterSettings::default(),
                &RenderSettings::default(),
                &pixmap_settings,
            );
            let w = pixmap.width() as usize;
            let h = pixmap.height() as usize;
            let rgba = pixmap.data_as_u8_slice();
            let mut img = ColorImage::from_rgba_unmultiplied([w, h], rgba);
            if rot != 0 {
                img = rotate_color_image(&img, rot);
            }
            // Keep cache bounded so memory stays light
            if self.render_cache.len() > 24 {
                self.render_cache.clear();
            }
            self.render_cache.insert(key, img);
        }
        self.render_cache.get(&key)
    }

    pub fn render_thumbnail(&mut self, page_index: usize) -> Option<&ColorImage> {
        if !self.thumb_cache.contains_key(&page_index) {
            let pages = self.hayro_pdf.pages();
            let page = pages.get(page_index)?;
            let pixmap_settings = PixmapSettings {
                x_scale: 0.22,
                y_scale: 0.22,
                ..Default::default()
            };
            let cache = RenderCache::new();
            let pixmap = render(
                page,
                &cache,
                &InterpreterSettings::default(),
                &RenderSettings::default(),
                &pixmap_settings,
            );
            let w = pixmap.width() as usize;
            let h = pixmap.height() as usize;
            let img = ColorImage::from_rgba_unmultiplied([w, h], pixmap.data_as_u8_slice());
            self.thumb_cache.insert(page_index, img);
        }
        self.thumb_cache.get(&page_index)
    }

    pub fn search_text(&self, query: &str) -> Vec<SearchHit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for (idx, txt) in self.page_texts.iter().enumerate() {
            let lower = txt.to_lowercase();
            if let Some(pos) = lower.find(&q) {
                let start = pos.saturating_sub(32);
                let end = (pos + q.len() + 48).min(txt.len());
                // Ensure UTF-8 char boundaries
                let safe_start = floor_char_boundary(txt, start);
                let safe_end = ceil_char_boundary(txt, end);
                let snippet = txt[safe_start..safe_end]
                    .replace('\n', " ")
                    .trim()
                    .to_string();
                hits.push(SearchHit {
                    page_index: idx,
                    snippet,
                });
            }
        }
        hits
    }

    pub fn save_to(&mut self, target_path: &Path) -> Result<()> {
        let mut doc_clone = self.lopdf_doc.clone();
        write_annotations_to_pdf(&mut doc_clone, &self.annotations)?;
        doc_clone
            .save(target_path)
            .with_context(|| format!("Falha ao salvar PDF em {}", target_path.display()))?;
        self.path = Some(target_path.to_path_buf());
        self.dirty = false;
        Ok(())
    }
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn rotate_color_image(img: &ColorImage, rot_deg: u16) -> ColorImage {
    let [w, h] = img.size;
    match rot_deg {
        90 => {
            let mut pixels = vec![eframe::egui::Color32::TRANSPARENT; w * h];
            for y in 0..h {
                for x in 0..w {
                    let nx = h - 1 - y;
                    let ny = x;
                    pixels[ny * h + nx] = img.pixels[y * w + x];
                }
            }
            ColorImage {
                size: [h, w],
                pixels,
            }
        }
        180 => {
            let mut pixels = img.pixels.clone();
            pixels.reverse();
            ColorImage {
                size: [w, h],
                pixels,
            }
        }
        270 => {
            let mut pixels = vec![eframe::egui::Color32::TRANSPARENT; w * h];
            for y in 0..h {
                for x in 0..w {
                    let nx = y;
                    let ny = w - 1 - x;
                    pixels[ny * h + nx] = img.pixels[y * w + x];
                }
            }
            ColorImage {
                size: [h, w],
                pixels,
            }
        }
        _ => img.clone(),
    }
}

fn extract_outline(doc: &Document) -> Vec<OutlineItem> {
    let mut items = Vec::new();
    let Ok(catalog) = doc.catalog() else {
        return items;
    };
    let Ok(outlines_ref) = catalog.get(b"Outlines").and_then(Object::as_reference) else {
        return items;
    };
    let Ok(outlines_dict) = doc.get_object(outlines_ref).and_then(Object::as_dict) else {
        return items;
    };
    let Ok(first_ref) = outlines_dict.get(b"First").and_then(Object::as_reference) else {
        return items;
    };

    let mut page_id_to_idx = HashMap::new();
    for (idx, (_, pid)) in doc.get_pages().into_iter().enumerate() {
        page_id_to_idx.insert(pid, idx);
    }

    collect_outline_node(doc, first_ref, 0, &page_id_to_idx, &mut items, 0);
    items
}

fn collect_outline_node(
    doc: &Document,
    node_id: lopdf::ObjectId,
    depth: usize,
    page_map: &HashMap<lopdf::ObjectId, usize>,
    out: &mut Vec<OutlineItem>,
    guard: usize,
) {
    if guard > 512 || depth > 6 {
        return;
    }
    let Ok(dict) = doc.get_object(node_id).and_then(Object::as_dict) else {
        return;
    };
    let title = dict
        .get(b"Title")
        .ok()
        .and_then(|o| match o {
            Object::String(bytes, _) => Some(String::from_utf8_lossy(bytes).to_string()),
            _ => None,
        })
        .unwrap_or_else(|| "Seção".to_string());

    let page_index = dict
        .get(b"Dest")
        .ok()
        .and_then(|o| o.as_array().ok())
        .and_then(|arr| arr.first())
        .and_then(|o| o.as_reference().ok())
        .and_then(|pid| page_map.get(&pid).copied());

    out.push(OutlineItem {
        title,
        page_index,
        depth,
    });

    if let Ok(first_child) = dict.get(b"First").and_then(Object::as_reference) {
        collect_outline_node(doc, first_child, depth + 1, page_map, out, guard + 1);
    }
    if let Ok(next_sib) = dict.get(b"Next").and_then(Object::as_reference) {
        collect_outline_node(doc, next_sib, depth, page_map, out, guard + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::PdfDocumentState;
    use lopdf::{dictionary, Document, Object, Stream};

    #[test]
    fn test_create_load_render_and_save_pdf() {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content = Stream::new(dictionary! {}, b"BT /F1 18 Tf 72 720 Td (RustReader Test) Tj ET".to_vec());
        let content_id = doc.add_object(content);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => content_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save in-memory PDF");

        let mut state = PdfDocumentState::from_bytes(None, bytes).expect("load with hayro+lopdf");
        assert_eq!(state.page_count, 1);
        let img = state.render_page_image(0, 1.0).expect("render page 0");
        assert!(img.size[0] > 100 && img.size[1] > 100);
    }
}
