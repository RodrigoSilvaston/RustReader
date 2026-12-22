use eframe::egui::Color32;
use lopdf::{dictionary, Document, Object, Stream};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnotationKind {
    Highlight,
    Underline,
    StrikeOut,
    TextNote,
    Freehand,
    VisualSignature,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NormalizedRect {
    /// Normalized coordinates [0.0..1.0] relative to page width/height (top-left origin)
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl NormalizedRect {
    pub fn normalized(a_x: f32, a_y: f32, b_x: f32, b_y: f32) -> Self {
        Self {
            x0: a_x.min(b_x).clamp(0.0, 1.0),
            y0: a_y.min(b_y).clamp(0.0, 1.0),
            x1: a_x.max(b_x).clamp(0.0, 1.0),
            y1: a_y.max(b_y).clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Annotation {
    pub id: u64,
    pub page_index: usize,
    pub kind: AnnotationKind,
    pub rect: NormalizedRect,
    pub color: [u8; 4],
    pub text: String,
    /// Normalized points for freehand drawing / rubrica: (x, y) in [0.0..1.0]
    pub points: Vec<(f32, f32)>,
}

impl Annotation {
    pub fn egui_color(&self) -> Color32 {
        Color32::from_rgba_unmultiplied(self.color[0], self.color[1], self.color[2], self.color[3])
    }
}

/// Persists in-memory annotations into the `lopdf::Document` as standard PDF `/Annots` objects
/// so that saved PDFs remain compatible with other PDF viewers.
pub fn write_annotations_to_pdf(doc: &mut Document, annotations: &[Annotation]) -> anyhow::Result<()> {
    if annotations.is_empty() {
        return Ok(());
    }

    let pages: Vec<(u32, lopdf::ObjectId)> = doc.get_pages().into_iter().collect();

    for ann in annotations {
        let Some(&(_, page_id)) = pages.get(ann.page_index) else {
            continue;
        };

        let (page_w, page_h) = page_media_box(doc, page_id).unwrap_or((595.0, 842.0));

        // Convert top-left normalized [0..1] to PDF bottom-left user space points
        let x0 = ann.rect.x0 * page_w;
        let x1 = ann.rect.x1 * page_w;
        let y_top = (1.0 - ann.rect.y0) * page_h;
        let y_bot = (1.0 - ann.rect.y1) * page_h;

        let r = ann.color[0] as f32 / 255.0;
        let g = ann.color[1] as f32 / 255.0;
        let b = ann.color[2] as f32 / 255.0;

        let pdf_rect = vec![
            Object::Real(x0),
            Object::Real(y_bot),
            Object::Real(x1.max(x0 + 12.0)),
            Object::Real(y_top.max(y_bot + 12.0)),
        ];

        let annot_obj = match ann.kind {
            AnnotationKind::Highlight => {
                let quads = vec![
                    Object::Real(x0),
                    Object::Real(y_top),
                    Object::Real(x1),
                    Object::Real(y_top),
                    Object::Real(x0),
                    Object::Real(y_bot),
                    Object::Real(x1),
                    Object::Real(y_bot),
                ];
                Object::Dictionary(dictionary! {
                    "Type" => "Annot",
                    "Subtype" => "Highlight",
                    "Rect" => pdf_rect,
                    "QuadPoints" => quads,
                    "C" => vec![Object::Real(r), Object::Real(g), Object::Real(b)],
                    "CA" => Object::Real(0.38),
                    "T" => Object::string_literal("RustReader"),
                    "Contents" => Object::string_literal(ann.text.clone()),
                })
            }
            AnnotationKind::Underline => {
                let quads = vec![
                    Object::Real(x0),
                    Object::Real(y_top),
                    Object::Real(x1),
                    Object::Real(y_top),
                    Object::Real(x0),
                    Object::Real(y_bot),
                    Object::Real(x1),
                    Object::Real(y_bot),
                ];
                Object::Dictionary(dictionary! {
                    "Type" => "Annot",
                    "Subtype" => "Underline",
                    "Rect" => pdf_rect,
                    "QuadPoints" => quads,
                    "C" => vec![Object::Real(r), Object::Real(g), Object::Real(b)],
                    "T" => Object::string_literal("RustReader"),
                })
            }
            AnnotationKind::StrikeOut => {
                let quads = vec![
                    Object::Real(x0),
                    Object::Real(y_top),
                    Object::Real(x1),
                    Object::Real(y_top),
                    Object::Real(x0),
                    Object::Real(y_bot),
                    Object::Real(x1),
                    Object::Real(y_bot),
                ];
                Object::Dictionary(dictionary! {
                    "Type" => "Annot",
                    "Subtype" => "StrikeOut",
                    "Rect" => pdf_rect,
                    "QuadPoints" => quads,
                    "C" => vec![Object::Real(r), Object::Real(g), Object::Real(b)],
                    "T" => Object::string_literal("RustReader"),
                })
            }
            AnnotationKind::TextNote => Object::Dictionary(dictionary! {
                "Type" => "Annot",
                "Subtype" => "FreeText",
                "Rect" => pdf_rect,
                "Contents" => Object::string_literal(ann.text.clone()),
                "DA" => Object::string_literal("0 0 0 rg /Helv 11 Tf"),
                "C" => vec![Object::Real(1.0), Object::Real(0.97), Object::Real(0.75)],
                "T" => Object::string_literal("RustReader"),
            }),
            AnnotationKind::Freehand | AnnotationKind::VisualSignature => {
                let mut ink_pts = Vec::with_capacity(ann.points.len() * 2);
                for &(px, py) in &ann.points {
                    ink_pts.push(Object::Real(px * page_w));
                    ink_pts.push(Object::Real((1.0 - py) * page_h));
                }
                if ink_pts.is_empty() {
                    ink_pts.push(Object::Real(x0));
                    ink_pts.push(Object::Real(y_bot));
                    ink_pts.push(Object::Real(x1));
                    ink_pts.push(Object::Real(y_top));
                }

                // Also draw a visual appearance stream so every viewer renders the stroke immediately
                let mut content = format!("q {:.3} {:.3} {:.3} RG 2 w 1 J 1 j ", r, g, b);
                if let Some(&(fx, fy)) = ann.points.first() {
                    content.push_str(&format!("{:.2} {:.2} m ", fx * page_w, (1.0 - fy) * page_h));
                    for &(px, py) in ann.points.iter().skip(1) {
                        content.push_str(&format!("{:.2} {:.2} l ", px * page_w, (1.0 - py) * page_h));
                    }
                    content.push_str("S ");
                }
                content.push_str("Q\n");

                let ap_stream = Stream::new(
                    dictionary! {
                        "Type" => "XObject",
                        "Subtype" => "Form",
                        "BBox" => vec![
                            Object::Real(0.0),
                            Object::Real(0.0),
                            Object::Real(page_w),
                            Object::Real(page_h),
                        ],
                    },
                    content.into_bytes(),
                );
                let ap_id = doc.add_object(ap_stream);

                Object::Dictionary(dictionary! {
                    "Type" => "Annot",
                    "Subtype" => "Ink",
                    "Rect" => pdf_rect,
                    "InkList" => vec![Object::Array(ink_pts)],
                    "C" => vec![Object::Real(r), Object::Real(g), Object::Real(b)],
                    "BS" => dictionary! { "W" => Object::Real(2.0), "S" => "S" },
                    "AP" => dictionary! { "N" => ap_id },
                    "Contents" => Object::string_literal(ann.text.clone()),
                    "T" => Object::string_literal("RustReader"),
                })
            }
        };

        let annot_id = doc.add_object(annot_obj);
        if let Ok(page_dict) = doc.get_object_mut(page_id).and_then(Object::as_dict_mut) {
            if let Ok(Object::Array(arr)) = page_dict.get_mut(b"Annots") {
                arr.push(Object::Reference(annot_id));
            } else {
                page_dict.set("Annots", vec![Object::Reference(annot_id)]);
            }
        }
    }

    Ok(())
}

fn page_media_box(doc: &Document, page_id: lopdf::ObjectId) -> Option<(f32, f32)> {
    let dict = doc.get_object(page_id).ok()?.as_dict().ok()?;
    let mb = dict.get(b"MediaBox").ok()?.as_array().ok()?;
    if mb.len() < 4 {
        return None;
    }
    let num = |o: &Object| -> Option<f32> {
        match o {
            Object::Integer(i) => Some(*i as f32),
            Object::Real(f) => Some(*f),
            _ => None,
        }
    };
    let x0 = num(&mb[0])?;
    let y0 = num(&mb[1])?;
    let x1 = num(&mb[2])?;
    let y1 = num(&mb[3])?;
    Some(((x1 - x0).abs(), (y1 - y0).abs()))
}
