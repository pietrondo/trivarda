use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    let path = &args[1];
    let data = std::fs::read(path).unwrap();
    let pe = s3_recomp::pe::Pe::parse(&data).unwrap();
    let image = pe.image(&data);
    let base = pe.image_base;
    let targets: Vec<(&str, u32)> = vec![
        ("RegQueryValueExA", 0x655024),
        ("RegEnumKeyExA", 0x65501C),
        ("RegQueryInfoKeyA", 0x655000),
        ("RegSetValueExA", 0x655004),
        ("RegCreateKeyExA", 0x655010),
    ];
    for (name, iat) in targets {
        let mut pattern: Vec<u8> = vec![0xFF, 0x15];
        pattern.extend_from_slice(&iat.to_le_bytes());
        let mut at = 0usize;
        while let Some(found) = image[at..].windows(6).position(|w| w == pattern.as_slice()) {
            let call = at + found;
            // look back for the pushes of the arguments
            let start = call.saturating_sub(64);
            let mut strings = Vec::new();
            let mut i = start;
            while i < call {
                if image[i] == 0x68 {
                    let va = u32::from_le_bytes([image[i+1], image[i+2], image[i+3], image[i+4]]);
                    let off = (va.wrapping_sub(base)) as usize;
                    if off < image.len() {
                        let mut text = Vec::new();
                        let mut k = off;
                        while k < image.len() && image[k] != 0 && text.len() < 60 {
                            text.push(image[k]);
                            k += 1;
                        }
                        if text.len() > 2 && text.iter().all(|b| (32..127).contains(b)) {
                            strings.push(String::from_utf8_lossy(&text).into_owned());
                        }
                    }
                    i += 5;
                } else {
                    i += 1;
                }
            }
            println!("{name} call at {:08X}: {:?}", base as u32 + call as u32, strings);
            at = call + 6;
        }
    }
}
