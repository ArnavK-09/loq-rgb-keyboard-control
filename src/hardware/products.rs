pub const VENDOR_ID: u16 = 0x048d;

pub const SUPPORTED_PRODUCTS: &[(u16, &str)] = &[
    (0xc955, "Lenovo Legion 2020 four-zone"),
    (0xc963, "IdeaPad Gaming 2021 four-zone"),
    (0xc965, "Lenovo Legion 2021 four-zone"),
    (0xc973, "IdeaPad Gaming 2022 four-zone"),
    (0xc975, "Lenovo Legion 2022 four-zone"),
    (0xc983, "Lenovo LOQ 2023 four-zone"),
    (0xc984, "Lenovo Legion 2023 four-zone"),
    (0xc985, "Lenovo Legion Pro 2023 four-zone"),
    (0xc993, "Lenovo LOQ 2024 four-zone"),
    (0xc994, "Lenovo Legion 2024 four-zone"),
    (0xc995, "Lenovo Legion Pro 2024 four-zone"),
];

pub fn supported_devices() -> &'static [(u16, &'static str)] {
    SUPPORTED_PRODUCTS
}

pub fn model_for(product_id: u16) -> Option<&'static str> {
    SUPPORTED_PRODUCTS
        .iter()
        .find(|(product, _)| *product == product_id)
        .map(|(_, model)| *model)
}
