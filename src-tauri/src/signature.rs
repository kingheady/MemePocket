//! 通过文件魔数识别常见图片格式。
//!
//! 仅检查未加密文件的字节签名，不依赖扩展名，不解析或解密任何加密导出文件。

/// 按魔数识别 PNG、JPEG、WebP、GIF、BMP。
///
/// 返回值为 `"png"`、`"jpg"`、`"webp"`、`"gif"`、`"bmp"`；
/// 数据过短、签名不匹配或疑似加密/损坏数据时返回 `None`。
pub fn detect(b: &[u8]) -> Option<&'static str> {
    const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    const JPEG_PREFIX: &[u8] = b"\xff\xd8\xff";

    if b.starts_with(PNG_SIGNATURE) {
        return Some("png");
    }

    // SOI 后的字节必须是标记字节，排除 00 与填充字节 FF。
    if b.len() >= 4 && b.starts_with(JPEG_PREFIX) && b[3] != 0x00 && b[3] != 0xff {
        return Some("jpg");
    }

    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return Some("webp");
    }

    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        return Some("gif");
    }

    if is_bmp(b) {
        return Some("bmp");
    }

    None
}

/// BMP 只有两个字节的魔数，额外检查文件头中的保留字段和像素偏移，
/// 避免把普通文本或其他以 "BM" 开头的数据误判为图片。
fn is_bmp(b: &[u8]) -> bool {
    if b.len() < 14 || &b[0..2] != b"BM" {
        return false;
    }

    if b[6..10].iter().any(|&byte| byte != 0) {
        return false;
    }

    let pixel_offset = u32::from_le_bytes([b[10], b[11], b[12], b[13]]);

    // 14 字节文件头加最小的 OS/2 BITMAPCOREHEADER（12 字节）。
    pixel_offset >= 26
}

#[cfg(test)]
mod tests {
    use super::detect;

    fn bmp_header(reserved: &[u8], pixel_offset: u32) -> Vec<u8> {
        let mut bytes = vec![
            b'B',
            b'M',
            0x36,
            0x00,
            0x00,
            0x00,
            reserved[0],
            reserved[1],
            reserved[2],
            reserved[3],
        ];
        bytes.extend_from_slice(&pixel_offset.to_le_bytes());
        bytes
    }

    #[test]
    fn detects_png_by_full_signature() {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&[0; 25]);
        assert_eq!(detect(&bytes), Some("png"));
    }

    #[test]
    fn rejects_truncated_or_corrupted_png() {
        assert_eq!(detect(b"\x89PNG\r\n\x1a"), None);
        assert_eq!(detect(b"\x89PNG\r\n\x1a\x00"), None);
        assert_eq!(detect(b"PNG\r\n\x1a\n"), None);
    }

    #[test]
    fn detects_jpeg_with_marker_after_soi() {
        assert_eq!(detect(b"\xff\xd8\xff\xe0"), Some("jpg"));
        assert_eq!(detect(b"\xff\xd8\xff\xe1rest"), Some("jpg"));
        assert_eq!(detect(b"\xff\xd8\xff\xdbrest"), Some("jpg"));
    }

    #[test]
    fn rejects_incomplete_or_invalid_jpeg() {
        assert_eq!(detect(b"\xff\xd8"), None);
        assert_eq!(detect(b"\xff\xd8\xff"), None);
        assert_eq!(detect(b"\xff\xd8\x00\xe0"), None);
        assert_eq!(detect(b"\xff\xd8\xff\x00"), None);
        assert_eq!(detect(b"\xff\xd8\xff\xff"), None);
    }

    #[test]
    fn detects_webp_by_riff_container_and_format() {
        let mut bytes = b"RIFF\x14\x00\x00\x00WEBP".to_vec();
        bytes.extend_from_slice(b"VP8 ");
        assert_eq!(detect(&bytes), Some("webp"));
    }

    #[test]
    fn rejects_other_riff_containers_and_truncated_webp() {
        assert_eq!(detect(b"RIFF\x14\x00\x00\x00WAVE"), None);
        assert_eq!(detect(b"RIFX\x14\x00\x00\x00WEBP"), None);
        assert_eq!(detect(b"RIFF\x14\x00\x00\x00WEB"), None);
    }

    #[test]
    fn detects_both_gif_versions() {
        assert_eq!(detect(b"GIF87a"), Some("gif"));
        assert_eq!(detect(b"GIF89a"), Some("gif"));
        assert_eq!(detect(b"GIF89a\x01\x00"), Some("gif"));
    }

    #[test]
    fn rejects_invalid_gif_signatures() {
        assert_eq!(detect(b"GIF89"), None);
        assert_eq!(detect(b"GIF90a"), None);
        assert_eq!(detect(b"GIF89b"), None);
        assert_eq!(detect(b"gif89a"), None);
    }

    #[test]
    fn detects_bmp_with_valid_header_fields() {
        assert_eq!(detect(&bmp_header(&[0; 4], 54)), Some("bmp"));
        assert_eq!(detect(&bmp_header(&[0; 4], 26)), Some("bmp"));
    }

    #[test]
    fn rejects_false_positive_bmp_headers() {
        assert_eq!(detect(b"BM"), None);
        assert_eq!(detect(b"BM text document"), None);
        assert_eq!(detect(&bmp_header(&[1, 0, 0, 0], 54)), None);
        assert_eq!(detect(&bmp_header(&[0; 4], 25)), None);
    }

    #[test]
    fn does_not_recognize_encrypted_or_arbitrary_data() {
        assert_eq!(detect(&[]), None);
        assert_eq!(detect(b"not an image"), None);

        // 模拟已加密或高熵数据；本函数不尝试解密或进一步解析。
        let encrypted_like = [
            0x4d, 0x42, 0x9e, 0x37, 0x91, 0x00, 0x41, 0x7f, 0x10, 0x88, 0x36, 0x00, 0x00, 0x00,
        ];
        assert_eq!(detect(&encrypted_like), None);

        let high_entropy = [
            0xa5, 0x3c, 0x7e, 0x91, 0x08, 0xf2, 0x6d, 0x44, 0xb9, 0x12, 0xe3, 0x5a, 0x0f, 0xc8,
        ];
        assert_eq!(detect(&high_entropy), None);
    }
}
