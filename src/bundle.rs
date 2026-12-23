//! Shareable map bundle (pass 35, outsider P1): decorative icons
//! live in a `.fg-decor.json` sidecar that Azgaar never sees, so
//! sharing a bare `.map` silently drops the prettiest layer. The
//! bundle is a plain store-only ZIP (no compression, no new
//! dependency) holding the `.map`, its decor sidecar when icons
//! exist, and a README saying exactly that. Unzip beside each
//! other and FantasyGenerator finds the icons again; Azgaar
//! opens the `.map` as usual and ignores the rest.

use crate::map::MapData;

/// CRC-32 (IEEE) for ZIP entries, table built per call (bundles
/// are rare and small; no lazy-static dependency).
fn crc32(bytes: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Minimal store-only ZIP: local headers + central directory,
/// fixed 1980-01-01 timestamps so bundles are reproducible.
pub fn zip_store(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let (nlen, dlen) = (name.len() as u16, data.len() as u32);
        // Local file header.
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
        out.extend_from_slice(&0u16.to_le_bytes()); // store
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0x21u16.to_le_bytes()); // 1980-01-01
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&dlen.to_le_bytes());
        out.extend_from_slice(&dlen.to_le_bytes());
        out.extend_from_slice(&nlen.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        // Central directory entry.
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // made by
        central.extend_from_slice(&20u16.to_le_bytes()); // needed
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&dlen.to_le_bytes());
        central.extend_from_slice(&dlen.to_le_bytes());
        central.extend_from_slice(&nlen.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // int attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // ext attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd_offset = out.len() as u32;
    let cd_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    out
}

/// Bundle bytes for a map: `<stem>.map` (saved through the normal
/// self-checking save path), `<stem>.map.fg-decor.json` when
/// decorative icons exist, and a README warning that the icons
/// are FantasyGenerator-only and travel in the sidecar.
/// Returns (zip bytes, decor icon count, sanitized stem).
/// Refuses when the decor sidecar failed to load: bundling then
/// would silently drop/shorten the icons — the exact failure
/// this export exists to prevent.
pub fn map_bundle(map: &MapData, stem: &str) -> Result<(Vec<u8>, usize, String), String> {
    if let Some(e) = &map.decor_sidecar_error {
        return Err(format!(
            "bundle refused: decor sidecar did not load cleanly ({e}); fix or move it aside first so no icons are silently dropped"));
    }
    // Entry names must never escape the zip root, whatever the
    // source filename contained.
    let stem_owned: String = stem.chars()
        .map(|c| if matches!(c, '/' | '\\' | '\0') { '-' } else { c })
        .collect();
    let stem_owned: String = stem_owned.trim_start_matches('.')
        .chars().take(100).collect();
    let stem = if stem_owned.is_empty() { "map" } else { &stem_owned };
    let tmp = crate::map::unique_temp_path(
        &std::env::temp_dir().join(format!("{stem}.map")), "");
    let saved = map.save(&tmp).map_err(|e| e.to_string())
        .and_then(|()| std::fs::read(&tmp).map_err(|e| e.to_string()));
    let _ = std::fs::remove_file(&tmp);
    let map_bytes = saved?;
    if map_bytes.len() > u32::MAX as usize - 1_000_000 {
        return Err("map too large for a store-only zip bundle".into());
    }
    let mut entries = vec![(format!("{stem}.map"), map_bytes)];
    if !map.decor.is_empty() {
        entries.push((format!("{stem}.map.fg-decor.json"),
            crate::icons::decor_to_json(&map.name, &map.decor).into_bytes()));
    }
    let readme = format!(
        "{name} — FantasyGenerator map bundle\n\
         ====================================\n\n\
         {stem}.map opens in Azgaar's Fantasy Map Generator and in\n\
         FantasyGenerator (the editor with honest scale).\n\n\
         {decor_note}",
        name = map.name,
        decor_note = if map.decor.is_empty() {
            "This map has no decorative icons, so there is no sidecar.\n".to_string()
        } else {
            format!("It carries {} decorative icon(s) in {stem}.map.fg-decor.json.\n\
                     Those icons are FantasyGenerator-only: Azgaar ignores\n\
                     the sidecar and never shows them. Keep the sidecar\n\
                     beside the .map (same folder, same name) or the icons\n\
                     will not load. Sharing the bare .map alone drops them\n\
                     silently — share this zip.\n", map.decor.len())
        });
    entries.push(("README.txt".into(), readme.into_bytes()));
    Ok((zip_store(&entries), map.decor.len(), stem.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_store_round_trips_through_central_directory() {
        // Known CRC-32 check value.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let zip = zip_store(&[
            ("ARE.map".into(), b"map-bytes".to_vec()),
            ("ARE.map.fg-decor.json".into(), b"{\"icons\":[]}".to_vec()),
            ("README.txt".into(), "héllo".as_bytes().to_vec()),
        ]);
        assert_eq!(&zip[0..4], &0x0403_4B50u32.to_le_bytes());
        // End-of-central-directory is the last 22 bytes.
        let eocd = &zip[zip.len() - 22..];
        assert_eq!(&eocd[0..4], &0x0605_4B50u32.to_le_bytes());
        assert_eq!(u16::from_le_bytes([eocd[10], eocd[11]]), 3);
        let cd_len = u32::from_le_bytes(eocd[12..16].try_into().unwrap()) as usize;
        let cd_off = u32::from_le_bytes(eocd[16..20].try_into().unwrap()) as usize;
        assert_eq!(cd_off + cd_len, zip.len() - 22);
        // Walk the central directory: names + local offsets sane.
        let mut p = cd_off;
        let mut names = Vec::new();
        for _ in 0..3 {
            assert_eq!(&zip[p..p + 4], &0x0201_4B50u32.to_le_bytes());
            let nlen = u16::from_le_bytes([zip[p + 28], zip[p + 29]]) as usize;
            let dlen = u32::from_le_bytes(zip[p + 24..p + 28].try_into().unwrap()) as usize;
            let off = u32::from_le_bytes(zip[p + 42..p + 46].try_into().unwrap()) as usize;
            assert_eq!(&zip[off..off + 4], &0x0403_4B50u32.to_le_bytes());
            // Stored data follows the 30-byte local header + name.
            let data = &zip[off + 30 + nlen..off + 30 + nlen + dlen];
            let crc = u32::from_le_bytes(zip[p + 16..p + 20].try_into().unwrap());
            assert_eq!(crc, crc32(data));
            names.push(String::from_utf8(zip[p + 46..p + 46 + nlen].to_vec()).unwrap());
            p += 46 + nlen;
        }
        assert_eq!(names, ["ARE.map", "ARE.map.fg-decor.json", "README.txt"]);
        // Empty bundle is still a valid zip.
        let empty = zip_store(&[]);
        assert_eq!(empty.len(), 22);
    }

    #[test]
    fn map_bundle_carries_decor_and_refuses_broken_sidecar() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/ARE.map");
        let mut map = crate::map::MapData::load(&path).unwrap();
        map.decor = vec![crate::icons::PlacedIcon {
            id: 1, kind: crate::icons::IconKind::Dragon,
            x: 700.0, y: 900.0, size: 64.0 }];
        // Hostile stem is sanitized in entry names and returned.
        let (zip, icons, stem) = map_bundle(&map, "../../evil").unwrap();
        assert_eq!(icons, 1);
        assert_eq!(stem, "-..-evil");
        let text = String::from_utf8_lossy(&zip);
        assert!(text.contains("-..-evil.map.fg-decor.json"));
        assert!(text.contains("share this zip"));
        assert!(!text.contains("../../evil.map"));
        // Broken sidecar: refuse rather than silently drop icons.
        map.decor_sidecar_error = Some("unparseable".into());
        let err = map_bundle(&map, "ARE").unwrap_err();
        assert!(err.contains("silently dropped"), "{err}");
        // No decor: README says so, no sidecar entry.
        map.decor_sidecar_error = None;
        map.decor.clear();
        let (zip, icons, _) = map_bundle(&map, "ARE").unwrap();
        assert_eq!(icons, 0);
        assert!(!String::from_utf8_lossy(&zip).contains("fg-decor"));
    }
}
