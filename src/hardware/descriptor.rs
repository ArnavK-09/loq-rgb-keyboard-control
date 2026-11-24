const USAGE_PAGE_ITEM: u8 = 0x05;
const USAGE_PAGE_ITEM_LONG: u8 = 0x06;
const USAGE_ITEM: u8 = 0x09;
const REPORT_ID_ITEM: u8 = 0x85;
const REPORT_SIZE_ITEM: u8 = 0x75;
const REPORT_COUNT_ITEM: u8 = 0x95;
const COLLECTION_ITEM: u8 = 0xa1;
const FEATURE_ITEM: u8 = 0xb1;
const END_COLLECTION_ITEM: u8 = 0xc0;

const VENDOR_USAGE_PAGE: u16 = 0xff89;
const LIGHTING_USAGE: u16 = 0x00cc;
const LIGHTING_REPORT_ID: u8 = 0xcc;
const LIGHTING_REPORT_SIZE: u32 = 8;
const LIGHTING_REPORT_COUNT: u32 = 0x20;

pub fn supports_lighting_feature_report(descriptor: &[u8]) -> bool {
    let mut index = 0;
    let mut usage_page = 0u16;
    let mut usage = 0u16;
    let mut report_id = 0u8;
    let mut report_size = 0u32;
    let mut report_count = 0u32;
    let mut in_lighting_collection = false;

    while index < descriptor.len() {
        let prefix = descriptor[index];
        index += 1;

        if prefix == 0xfe {
            if index + 2 > descriptor.len() {
                return false;
            }
            let size = descriptor[index] as usize;
            index += 2;
            if index + size > descriptor.len() {
                return false;
            }
            index += size;
            continue;
        }

        let data_len = match prefix & 0x03 {
            3 => 4,
            size => size as usize,
        };
        if index + data_len > descriptor.len() {
            return false;
        }

        let data = &descriptor[index..index + data_len];
        index += data_len;

        let item_type = (prefix >> 2) & 0x03;
        let value = little_endian(data);

        match (item_type, prefix) {
            (1, USAGE_PAGE_ITEM) => usage_page = value as u16,
            (1, USAGE_PAGE_ITEM_LONG) => usage_page = value as u16,
            (1, REPORT_ID_ITEM) => report_id = value as u8,
            (1, REPORT_SIZE_ITEM) => report_size = value,
            (1, REPORT_COUNT_ITEM) => report_count = value,
            (2, USAGE_ITEM) => usage = value as u16,
            (0, COLLECTION_ITEM) => {
                in_lighting_collection = usage_page == VENDOR_USAGE_PAGE && usage == LIGHTING_USAGE;
            }
            (0, FEATURE_ITEM) => {
                if in_lighting_collection
                    && report_id == LIGHTING_REPORT_ID
                    && report_size == LIGHTING_REPORT_SIZE
                    && report_count == LIGHTING_REPORT_COUNT
                {
                    return true;
                }
            }
            (0, END_COLLECTION_ITEM) => in_lighting_collection = false,
            _ => {}
        }
    }

    false
}

fn little_endian(data: &[u8]) -> u32 {
    data.iter().enumerate().fold(0u32, |value, (index, byte)| {
        value | ((*byte as u32) << (index * 8))
    })
}

#[cfg(test)]
mod tests {
    use super::supports_lighting_feature_report;

    const LIGHTING_DESCRIPTOR: &[u8] = &[
        0x06, 0x89, 0xff, 0x09, 0x10, 0xa1, 0x01, 0x85, 0x5a, 0x09, 0x01, 0x15, 0x00, 0x26, 0xff,
        0x00, 0x75, 0x08, 0x95, 0x10, 0xb1, 0x00, 0xc0, 0x06, 0x89, 0xff, 0x09, 0x07, 0xa1, 0x01,
        0x85, 0x07, 0x09, 0x01, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0xbf, 0xb1, 0x00,
        0xc0, 0x06, 0x89, 0xff, 0x09, 0xcc, 0xa1, 0x01, 0x85, 0xcc, 0x09, 0x01, 0x15, 0x00, 0x26,
        0xff, 0x00, 0x75, 0x08, 0x95, 0x20, 0xb1, 0x00, 0xc0,
    ];

    #[test]
    fn detects_the_lighting_collection() {
        assert!(supports_lighting_feature_report(LIGHTING_DESCRIPTOR));
    }

    #[test]
    fn rejects_a_keyboard_only_descriptor() {
        let descriptor = &[
            0x05, 0x01, 0x09, 0x06, 0xa1, 0x01, 0x85, 0x01, 0x75, 0x08, 0x95, 0x06, 0x81, 0x00,
            0xc0,
        ];
        assert!(!supports_lighting_feature_report(descriptor));
    }

    #[test]
    fn rejects_truncated_descriptors() {
        assert!(!supports_lighting_feature_report(&[0x06, 0x89]));
        assert!(!supports_lighting_feature_report(&[0xfe, 0x01]));
    }
}
