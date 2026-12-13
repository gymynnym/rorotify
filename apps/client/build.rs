use std::{fs, path::Path};

const BUNDLED_FONTS: [&str; 10] = [
    "IBMPlexSans-Regular.otf",
    "IBMPlexSans-SemiBold.otf",
    "IBMPlexSansKR-Regular.otf",
    "IBMPlexSansKR-SemiBold.otf",
    "IBMPlexSansJP-Regular.otf",
    "IBMPlexSansJP-SemiBold.otf",
    "IBMPlexSansSC-Regular.otf",
    "IBMPlexSansSC-SemiBold.otf",
    "IBMPlexSansTC-Regular.otf",
    "IBMPlexSansTC-SemiBold.otf",
];

const USE_TYPO_METRICS: u16 = 0x0080;
const SFNT_CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;

fn main() {
    let target = std::env::var("TARGET").expect("Cargo target triple");
    let arch = target.split('-').next().expect("Target architecture");
    println!("cargo:rustc-env=ROROTIFY_TARGET_ARCH={arch}");
    normalize_bundled_fonts();
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=rorotify.rc");
        println!("cargo:rerun-if-changed=../../assets/brand/rorotify.ico");
        embed_resource::compile("rorotify.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}

fn normalize_bundled_fonts() {
    let out_dir = Path::new(&std::env::var("OUT_DIR").expect("Cargo OUT_DIR")).join("fonts");
    fs::create_dir_all(&out_dir).expect("create normalized fonts directory");

    for file in BUNDLED_FONTS {
        let src_path = format!("../../assets/fonts/ibm-plex/{file}");
        println!("cargo:rerun-if-changed={src_path}");
        let mut bytes = fs::read(&src_path).expect("read bundled font");
        normalize_vertical_metrics(&mut bytes);
        let dst_path = out_dir.join(file);
        if fs::read(&dst_path).ok().as_deref() != Some(bytes.as_slice()) {
            fs::write(&dst_path, &bytes).expect("write normalized font");
        }
    }
}

#[derive(Clone, Copy)]
struct TableRecord {
    entry_offset: usize,
    offset: usize,
    length: usize,
}

fn normalize_vertical_metrics(font: &mut [u8]) {
    let head = find_table(font, b"head").expect("head table");
    let hhea = find_table(font, b"hhea").expect("hhea table");
    let os2 = find_table(font, b"OS/2").expect("OS/2 table");

    assert!(head.length >= 12, "head table too short");
    assert!(hhea.length >= 10, "hhea table too short");
    assert!(os2.length >= 78, "OS/2 table too short");

    let os2_version = read_u16(font, os2.offset);
    assert!(
        os2_version >= 4,
        "OS/2 version must support USE_TYPO_METRICS"
    );

    let ascender = read_i16(font, hhea.offset + 4);
    let descender = read_i16(font, hhea.offset + 6);

    // Zero lineGap and enable USE_TYPO_METRICS so DirectWrite matches CoreText and skrifa.
    write_i16(font, hhea.offset + 8, 0);

    let fs_selection = read_u16(font, os2.offset + 62) | USE_TYPO_METRICS;
    write_u16(font, os2.offset + 62, fs_selection);
    write_i16(font, os2.offset + 68, ascender);
    write_i16(font, os2.offset + 70, descender);
    write_i16(font, os2.offset + 72, 0);

    update_table_checksum(font, hhea);
    update_table_checksum(font, os2);

    write_u32(font, head.offset + 8, 0);
    let total_checksum = sfnt_checksum(font);
    write_u32(
        font,
        head.offset + 8,
        SFNT_CHECKSUM_MAGIC.wrapping_sub(total_checksum),
    );
}

fn find_table(font: &[u8], tag: &[u8; 4]) -> Option<TableRecord> {
    if font.len() < 12 {
        return None;
    }
    let num_tables = usize::from(read_u16(font, 4));
    for index in 0..num_tables {
        let entry_offset = 12 + index * 16;
        if entry_offset + 16 > font.len() {
            return None;
        }
        if &font[entry_offset..entry_offset + 4] == tag {
            let offset = read_u32(font, entry_offset + 8) as usize;
            let length = read_u32(font, entry_offset + 12) as usize;
            if offset.checked_add(length)? <= font.len() {
                return Some(TableRecord {
                    entry_offset,
                    offset,
                    length,
                });
            }
            return None;
        }
    }
    None
}

fn update_table_checksum(font: &mut [u8], table: TableRecord) {
    let checksum = sfnt_checksum(&font[table.offset..table.offset + table.length]);
    write_u32(font, table.entry_offset + 4, checksum);
}

fn sfnt_checksum(slice: &[u8]) -> u32 {
    let (chunks, rem) = slice.as_chunks::<4>();
    let mut sum = 0u32;
    for chunk in chunks {
        sum = sum.wrapping_add(u32::from_be_bytes(*chunk));
    }
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_i16(bytes: &[u8], offset: usize) -> i16 {
    i16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn write_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

fn write_i16(bytes: &mut [u8], offset: usize, value: i16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}
