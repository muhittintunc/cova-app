/// Platform katmanı hata tipi.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("bu platformda desteklenmiyor: {0}")]
    Unsupported(&'static str),
    #[error("cihaz bulunamadı: {0}")]
    DeviceNotFound(String),
    #[error("geçersiz değer: {0}")]
    InvalidArgument(String),
    #[error("işletim sistemi çağrısı başarısız: {0}")]
    Os(String),
}
