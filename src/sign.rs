use anyhow::{anyhow, Context, Result};
use chrono::Local;
use cms::builder::{SignedDataBuilder, SignerInfoBuilder};
use cms::content_info::ContentInfo;
use const_oid::db::rfc5911::{ID_DATA, ID_SIGNED_DATA};
use der::{Decode, Encode};
use lopdf::{dictionary, Document, Object, Stream};
use p12_keystore::{KeyStore, KeyStoreEntry, Pkcs12ImportPolicy};
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::RsaPrivateKey;
use sha2::Sha256;
use spki::AlgorithmIdentifierOwned;
use std::path::Path;
use x509_cert::Certificate;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct PdfSignatureInfo {
    pub field_name: String,
    pub signer_name: String,
    pub reason: String,
    pub signing_time: String,
    pub sub_filter: String,
    pub byte_range_valid: bool,
}

#[derive(Clone, Debug)]
pub struct SignRequest {
    pub pfx_path: std::path::PathBuf,
    pub password: String,
    pub reason: String,
    pub location: String,
    pub page_index: usize,
    /// Normalized rect [0..1] for visual signature stamp (optional)
    pub visual_rect: Option<(f32, f32, f32, f32)>,
    pub signer_display_name: String,
}

/// Inspects existing digital signature fields (`/FT /Sig`) in the PDF document.
pub fn inspect_signatures(doc: &Document, raw_bytes: &[u8]) -> Vec<PdfSignatureInfo> {
    let mut found = Vec::new();
    for (_id, obj) in doc.objects.iter() {
        let Ok(dict) = obj.as_dict() else { continue };
        let is_sig_type = dict
            .get(b"Type")
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| n == b"Sig")
            .unwrap_or(false);
        let is_sig_field = dict
            .get(b"FT")
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| n == b"Sig")
            .unwrap_or(false);

        if !is_sig_type && !is_sig_field {
            continue;
        }

        // If it's a widget/field referencing /V, resolve /V
        let sig_dict = if let Ok(v_ref) = dict.get(b"V").and_then(Object::as_reference) {
            match doc.get_object(v_ref).and_then(Object::as_dict) {
                Ok(d) => d,
                Err(_) => dict,
            }
        } else {
            dict
        };

        let sub_filter = sig_dict
            .get(b"SubFilter")
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| String::from_utf8_lossy(n).to_string())
            .unwrap_or_default();

        if sub_filter.is_empty() && !is_sig_type {
            continue;
        }

        let field_name = dict
            .get(b"T")
            .ok()
            .and_then(obj_to_string)
            .unwrap_or_else(|| "Assinatura".to_string());
        let signer_name = sig_dict
            .get(b"Name")
            .ok()
            .and_then(obj_to_string)
            .unwrap_or_else(|| "Certificado Digital".to_string());
        let reason = sig_dict
            .get(b"Reason")
            .ok()
            .and_then(obj_to_string)
            .unwrap_or_default();
        let signing_time = sig_dict
            .get(b"M")
            .ok()
            .and_then(obj_to_string)
            .unwrap_or_default();

        let byte_range_valid = sig_dict
            .get(b"ByteRange")
            .ok()
            .and_then(|o| o.as_array().ok())
            .map(|arr| {
                if arr.len() != 4 {
                    return false;
                }
                let nums: Vec<usize> = arr
                    .iter()
                    .filter_map(|v| v.as_i64().ok().map(|i| i.max(0) as usize))
                    .collect();
                nums.len() == 4
                    && nums[0] == 0
                    && nums[1] > 0
                    && nums[2] > nums[1]
                    && nums[2] + nums[3] <= raw_bytes.len()
            })
            .unwrap_or(false);

        found.push(PdfSignatureInfo {
            field_name,
            signer_name,
            reason,
            signing_time,
            sub_filter,
            byte_range_valid,
        });
    }
    found
}

/// Validates and reads basic info from an A1 `.pfx`/`.p12` keystore.
pub fn preview_pfx_certificate(pfx_path: &Path, password: &str) -> Result<String> {
    let bytes = std::fs::read(pfx_path)
        .with_context(|| format!("Não foi possível ler o certificado {}", pfx_path.display()))?;
    let ks = KeyStore::from_pkcs12(&bytes, password, Pkcs12ImportPolicy::default())
        .map_err(|e| anyhow!("Senha incorreta ou arquivo PFX/P12 inválido: {:?}", e))?;

    for (alias, entry) in ks.entries() {
        if let KeyStoreEntry::PrivateKeyChain(chain) = entry {
            if let Some(leaf) = chain.certs().first() {
                if let Ok(cert) = Certificate::from_der(leaf.as_der()) {
                    return Ok(format!(
                        "Alias: {} | Titular: {}",
                        alias, cert.tbs_certificate.subject
                    ));
                }
                return Ok(format!("Certificado carregado (alias: {})", alias));
            }
        }
    }
    Err(anyhow!("Nenhuma chave privada com certificado encontrada no PFX/P12"))
}

/// Signs a PDF file using an A1 `.pfx`/`.p12` certificate with `adbe.pkcs7.detached` (CMS/PAdES).
pub fn sign_pdf_with_pfx(
    input_pdf_bytes: &[u8],
    output_path: &Path,
    req: &SignRequest,
) -> Result<()> {
    let pfx_bytes = std::fs::read(&req.pfx_path)
        .with_context(|| format!("Não foi possível ler {}", req.pfx_path.display()))?;
    let ks = KeyStore::from_pkcs12(&pfx_bytes, &req.password, Pkcs12ImportPolicy::default())
        .map_err(|e| anyhow!("Falha ao abrir PFX/P12 (verifique a senha): {:?}", e))?;

    let mut leaf_der_opt = None;
    let mut key_der_opt = None;
    let mut chain_ders = Vec::new();

    for (_alias, entry) in ks.entries() {
        if let KeyStoreEntry::PrivateKeyChain(chain) = entry {
            key_der_opt = Some(chain.key().as_der().to_vec());
            for (i, c) in chain.certs().iter().enumerate() {
                if i == 0 {
                    leaf_der_opt = Some(c.as_der().to_vec());
                }
                chain_ders.push(c.as_der().to_vec());
            }
            break;
        }
    }

    let leaf_der = leaf_der_opt.ok_or_else(|| anyhow!("Certificado A1 não encontrado no PFX"))?;
    let key_der = key_der_opt.ok_or_else(|| anyhow!("Chave privada não encontrada no PFX"))?;

    let cert = Certificate::from_der(&leaf_der)
        .map_err(|e| anyhow!("Erro ao decodificar certificado X.509: {:?}", e))?;
    let rsa_key = RsaPrivateKey::from_pkcs8_der(&key_der)
        .map_err(|e| anyhow!("Chave privada RSA PKCS#8 esperada: {:?}", e))?;

    // Prepare PDF with signature placeholder
    let mut doc = Document::load_mem(input_pdf_bytes)
        .map_err(|e| anyhow!("Erro ao carregar PDF para assinatura: {}", e))?;

    let pages: Vec<(u32, lopdf::ObjectId)> = doc.get_pages().into_iter().collect();
    let &(_, page_id) = pages
        .get(req.page_index)
        .or_else(|| pages.first())
        .ok_or_else(|| anyhow!("Documento sem páginas"))?;

    let now_str = Local::now().format("D:%Y%m%d%H%M%S%z").to_string();
    let signer_label = if req.signer_display_name.trim().is_empty() {
        cert.tbs_certificate.subject.to_string()
    } else {
        req.signer_display_name.clone()
    };

    // Reserve 16384 hex chars (8192 bytes) for CMS signature
    const SIG_HEX_LEN: usize = 16384;
    let placeholder_contents = vec![0u8; SIG_HEX_LEN / 2];

    let sig_dict_id = doc.add_object(dictionary! {
        "Type" => "Sig",
        "Filter" => "Adobe.PPKLite",
        "SubFilter" => "adbe.pkcs7.detached",
        "Name" => Object::string_literal(signer_label.clone()),
        "Reason" => Object::string_literal(req.reason.clone()),
        "Location" => Object::string_literal(req.location.clone()),
        "M" => Object::string_literal(now_str.clone()),
        "ByteRange" => vec![
            Object::Integer(0),
            Object::Integer(1_000_000_000),
            Object::Integer(1_000_000_000),
            Object::Integer(1_000_000_000),
        ],
        "Contents" => Object::String(placeholder_contents, lopdf::StringFormat::Hexadecimal),
    });

    // Optional visual signature stamp
    let (rect_arr, ap_opt) = if let Some((x0, y0, x1, y1)) = req.visual_rect {
        let (pw, ph) = (595.0f32, 842.0f32);
        let px0 = x0 * pw;
        let px1 = (x1 * pw).max(px0 + 120.0);
        let py_top = (1.0 - y0) * ph;
        let py_bot = ((1.0 - y1) * ph).min(py_top - 36.0);
        let stamp_text = format!(
            "q 0.95 0.97 1.0 rg 0.15 0.39 0.92 RG 1 w {:.1} {:.1} {:.1} {:.1} re B BT /Helv 8 Tf 0.1 0.15 0.25 rg {:.1} {:.1} Td (Assinado digitalmente por: {}) Tj 0 -11 Td ({}) Tj ET Q\n",
            px0,
            py_bot,
            px1 - px0,
            py_top - py_bot,
            px0 + 6.0,
            py_top - 14.0,
            sanitize_pdf_text(&signer_label),
            sanitize_pdf_text(&Local::now().format("%d/%m/%Y %H:%M").to_string()),
        );
        let ap_stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => vec![
                    Object::Real(0.0),
                    Object::Real(0.0),
                    Object::Real(pw),
                    Object::Real(ph),
                ],
            },
            stamp_text.into_bytes(),
        );
        let ap_id = doc.add_object(ap_stream);
        (
            vec![
                Object::Real(px0),
                Object::Real(py_bot),
                Object::Real(px1),
                Object::Real(py_top),
            ],
            Some(ap_id),
        )
    } else {
        (
            vec![
                Object::Real(0.0),
                Object::Real(0.0),
                Object::Real(0.0),
                Object::Real(0.0),
            ],
            None,
        )
    };

    let mut widget_dict = dictionary! {
        "Type" => "Annot",
        "Subtype" => "Widget",
        "FT" => "Sig",
        "T" => Object::string_literal(format!("RustReaderSig_{}", Local::now().timestamp())),
        "F" => Object::Integer(132),
        "Rect" => rect_arr,
        "P" => Object::Reference(page_id),
        "V" => Object::Reference(sig_dict_id),
    };
    if let Some(ap_id) = ap_opt {
        widget_dict.set("AP", dictionary! { "N" => ap_id });
    }
    let widget_id = doc.add_object(widget_dict);

    // Attach widget to page /Annots and catalog /AcroForm
    if let Ok(page_dict) = doc.get_object_mut(page_id).and_then(Object::as_dict_mut) {
        if let Ok(Object::Array(arr)) = page_dict.get_mut(b"Annots") {
            arr.push(Object::Reference(widget_id));
        } else {
            page_dict.set("Annots", vec![Object::Reference(widget_id)]);
        }
    }

    if let Ok(cat_id) = doc.trailer.get(b"Root").and_then(Object::as_reference) {
        if let Ok(cat_dict) = doc.get_object_mut(cat_id).and_then(Object::as_dict_mut) {
            if let Ok(Object::Dictionary(acro)) = cat_dict.get_mut(b"AcroForm") {
                acro.set("SigFlags", Object::Integer(3));
                if let Ok(Object::Array(fields)) = acro.get_mut(b"Fields") {
                    fields.push(Object::Reference(widget_id));
                } else {
                    acro.set("Fields", vec![Object::Reference(widget_id)]);
                }
            } else {
                cat_dict.set(
                    "AcroForm",
                    dictionary! {
                        "SigFlags" => Object::Integer(3),
                        "Fields" => vec![Object::Reference(widget_id)],
                    },
                );
            }
        }
    }

    let mut pdf_buf = Vec::new();
    doc.save_to(&mut pdf_buf)
        .map_err(|e| anyhow!("Erro ao serializar PDF para assinatura: {}", e))?;

    // Locate the placeholder `/Contents <0000...>` and `/ByteRange [0 1000000000 1000000000 1000000000]`
    let needle_hex = format!("<{}>", "0".repeat(SIG_HEX_LEN));
    let contents_pos = pdf_buf
        .windows(needle_hex.len())
        .position(|w| w == needle_hex.as_bytes())
        .ok_or_else(|| anyhow!("Não foi possível localizar o campo /Contents no PDF"))?;

    let contents_start = contents_pos; // includes '<'
    let contents_end = contents_pos + needle_hex.len(); // right after '>'

    let br_needle = b"[0 1000000000 1000000000 1000000000]";
    let br_pos = pdf_buf
        .windows(br_needle.len())
        .position(|w| w == br_needle)
        .ok_or_else(|| anyhow!("Não foi possível localizar o campo /ByteRange no PDF"))?;

    let br0 = 0usize;
    let br1 = contents_start;
    let br2 = contents_end;
    let br3 = pdf_buf.len() - contents_end;
    let new_br = format!("[{} {} {} {}]", br0, br1, br2, br3);
    if new_br.len() > br_needle.len() {
        return Err(anyhow!("ByteRange excedeu o espaço reservado"));
    }
    let padded_br = format!("{:<width$}", new_br, width = br_needle.len());
    pdf_buf[br_pos..br_pos + br_needle.len()].copy_from_slice(padded_br.as_bytes());

    // Compute CMS SignedData over the two ByteRange slices
    let mut signed_bytes = Vec::with_capacity(br1 + br3);
    signed_bytes.extend_from_slice(&pdf_buf[br0..br1]);
    signed_bytes.extend_from_slice(&pdf_buf[br2..br2 + br3]);

    let cms_der = build_cms_detached(&signed_bytes, &cert, &rsa_key, &chain_ders)?;
    let cms_hex = hex::encode_upper(&cms_der);
    if cms_hex.len() > SIG_HEX_LEN {
        return Err(anyhow!(
            "Assinatura CMS ({} bytes) excedeu o buffer reservado",
            cms_der.len()
        ));
    }

    let padded_hex = format!("{:0<width$}", cms_hex, width = SIG_HEX_LEN);
    pdf_buf[contents_start + 1..contents_end - 1].copy_from_slice(padded_hex.as_bytes());

    std::fs::write(output_path, &pdf_buf)
        .with_context(|| format!("Falha ao gravar PDF assinado em {}", output_path.display()))?;

    Ok(())
}

fn build_cms_detached(
    data: &[u8],
    cert: &Certificate,
    rsa_key: &RsaPrivateKey,
    chain_ders: &[Vec<u8>],
) -> Result<Vec<u8>> {
    let signing_key = SigningKey::<Sha256>::new(rsa_key.clone());
    let digest_alg = AlgorithmIdentifierOwned {
        oid: const_oid::db::rfc5912::ID_SHA_256,
        parameters: Some(der::Any::null()),
    };

    let signer_id = cms::signed_data::SignerIdentifier::IssuerAndSerialNumber(
        cms::cert::IssuerAndSerialNumber {
            issuer: cert.tbs_certificate.issuer.clone(),
            serial_number: cert.tbs_certificate.serial_number.clone(),
        },
    );

    let mut builder = SignedDataBuilder::new(&cms::signed_data::EncapsulatedContentInfo {
        econtent_type: ID_DATA,
        econtent: None,
    });

    for c_der in chain_ders {
        if let Ok(c) = Certificate::from_der(c_der) {
            let _ = builder.add_certificate(cms::cert::CertificateChoices::Certificate(c));
        }
    }

    let signer_builder = SignerInfoBuilder::new(
        &signing_key,
        signer_id,
        digest_alg,
        &cms::signed_data::EncapsulatedContentInfo {
            econtent_type: ID_DATA,
            econtent: None,
        },
        Some(data),
    )
    .map_err(|e| anyhow!("Erro ao inicializar SignerInfoBuilder: {:?}", e))?;

    builder
        .add_signer_info::<SigningKey<Sha256>, rsa::pkcs1v15::Signature>(signer_builder)
        .map_err(|e| anyhow!("Erro ao adicionar assinante CMS: {:?}", e))?;

    let signed_data = builder
        .build()
        .map_err(|e| anyhow!("Erro ao construir SignedData CMS: {:?}", e))?;

    let content_info = ContentInfo {
        content_type: ID_SIGNED_DATA,
        content: der::Any::encode_from(&signed_data)
            .map_err(|e| anyhow!("Erro ao codificar SignedData: {:?}", e))?,
    };

    content_info
        .to_der()
        .map_err(|e| anyhow!("Erro ao serializar ContentInfo DER: {:?}", e))
}

fn obj_to_string(obj: &Object) -> Option<String> {
    match obj {
        Object::String(b, _) => Some(String::from_utf8_lossy(b).to_string()),
        Object::Name(b) => Some(String::from_utf8_lossy(b).to_string()),
        _ => None,
    }
}

fn sanitize_pdf_text(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '(' | ')' | '\\' => ' ',
            _ if c.is_ascii() => c,
            _ => '?',
        })
        .collect()
}
