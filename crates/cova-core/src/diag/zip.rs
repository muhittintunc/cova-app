//! Tanılama paketi için en küçük ZIP yazıcısı: sıkıştırmasız (stored) girdiler,
//! CRC-32 ve merkezi dizin. Yeni bir bağımlılık eklememek için elle yazıldı;
//! Windows Gezgini, 7-Zip ve `unzip` bu biçimi açar.

/// IEEE 802.3 CRC-32 (ZIP'in kullandığı).
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Unix saniyesini MS-DOS tarih/saatine çevirir (UTC; 1980 öncesi 1980'e sabitlenir).
fn dos_datetime(unix_secs: u64) -> (u16, u16) {
    let days = i64::try_from(unix_secs / 86_400).unwrap_or(0);
    let rem = unix_secs % 86_400;
    let (y, m, d) = crate::ai::time::civil_from_days(days);
    if y < 1980 {
        return (0, (1 << 5) | 1);
    }
    let y = u16::try_from((y - 1980).min(127)).unwrap_or(0);
    let m = u16::try_from(m).unwrap_or(1);
    let d = u16::try_from(d).unwrap_or(1);
    let h = u16::try_from(rem / 3600).unwrap_or(0);
    let min = u16::try_from((rem % 3600) / 60).unwrap_or(0);
    let s = u16::try_from((rem % 60) / 2).unwrap_or(0);
    ((h << 11) | (min << 5) | s, (y << 9) | (m << 5) | d)
}

#[derive(Debug)]
struct Entry {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
}

/// Bellekte ZIP oluşturur. Toplam boyut 4 GB'ın altında kalmalıdır (ZIP64 yok);
/// tanılama paketi birkaç MB'tır.
#[derive(Debug)]
pub struct ZipBuilder {
    out: Vec<u8>,
    entries: Vec<Entry>,
    time: u16,
    date: u16,
}

/// ZIP sınırı aşıldı (dosya 4 GB'tan büyük ya da 65535'ten fazla girdi).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("ZIP sınırı aşıldı")]
pub struct ZipTooLarge;

impl ZipBuilder {
    /// Tüm girdilere `unix_secs` zaman damgası yazılır.
    #[must_use]
    pub fn new(unix_secs: u64) -> Self {
        let (time, date) = dos_datetime(unix_secs);
        Self {
            out: Vec::new(),
            entries: Vec::new(),
            time,
            date,
        }
    }

    /// Bir dosya ekler. Ad `/` ile ayrılmış göreli yol olmalıdır; `..` ve baştaki
    /// `/` atılır.
    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<(), ZipTooLarge> {
        let name: String = name
            .replace('\\', "/")
            .split('/')
            .filter(|p| !p.is_empty() && *p != "." && *p != "..")
            .collect::<Vec<_>>()
            .join("/");
        let size = u32::try_from(data.len()).map_err(|_| ZipTooLarge)?;
        let offset = u32::try_from(self.out.len()).map_err(|_| ZipTooLarge)?;
        let name_len = u16::try_from(name.len()).map_err(|_| ZipTooLarge)?;
        if self.entries.len() >= usize::from(u16::MAX) {
            return Err(ZipTooLarge);
        }
        let crc = crc32(data);
        let o = &mut self.out;
        o.extend_from_slice(&0x0403_4b50_u32.to_le_bytes());
        o.extend_from_slice(&20_u16.to_le_bytes()); // gereken sürüm
        o.extend_from_slice(&0x0800_u16.to_le_bytes()); // ad UTF-8
        o.extend_from_slice(&0_u16.to_le_bytes()); // stored
        o.extend_from_slice(&self.time.to_le_bytes());
        o.extend_from_slice(&self.date.to_le_bytes());
        o.extend_from_slice(&crc.to_le_bytes());
        o.extend_from_slice(&size.to_le_bytes());
        o.extend_from_slice(&size.to_le_bytes());
        o.extend_from_slice(&name_len.to_le_bytes());
        o.extend_from_slice(&0_u16.to_le_bytes());
        o.extend_from_slice(name.as_bytes());
        o.extend_from_slice(data);
        if u32::try_from(self.out.len()).is_err() {
            return Err(ZipTooLarge);
        }
        self.entries.push(Entry {
            name,
            crc,
            size,
            offset,
        });
        Ok(())
    }

    /// Merkezi dizini yazar ve ZIP baytlarını döndürür.
    pub fn finish(mut self) -> Result<Vec<u8>, ZipTooLarge> {
        let cd_start = u32::try_from(self.out.len()).map_err(|_| ZipTooLarge)?;
        for e in &self.entries {
            let o = &mut self.out;
            o.extend_from_slice(&0x0201_4b50_u32.to_le_bytes());
            o.extend_from_slice(&20_u16.to_le_bytes()); // yapan sürüm
            o.extend_from_slice(&20_u16.to_le_bytes()); // gereken sürüm
            o.extend_from_slice(&0x0800_u16.to_le_bytes());
            o.extend_from_slice(&0_u16.to_le_bytes());
            o.extend_from_slice(&self.time.to_le_bytes());
            o.extend_from_slice(&self.date.to_le_bytes());
            o.extend_from_slice(&e.crc.to_le_bytes());
            o.extend_from_slice(&e.size.to_le_bytes());
            o.extend_from_slice(&e.size.to_le_bytes());
            let name_len = u16::try_from(e.name.len()).map_err(|_| ZipTooLarge)?;
            o.extend_from_slice(&name_len.to_le_bytes());
            o.extend_from_slice(&0_u16.to_le_bytes()); // ek alan
            o.extend_from_slice(&0_u16.to_le_bytes()); // yorum
            o.extend_from_slice(&0_u16.to_le_bytes()); // disk
            o.extend_from_slice(&0_u16.to_le_bytes()); // iç öznitelik
            o.extend_from_slice(&0_u32.to_le_bytes()); // dış öznitelik
            o.extend_from_slice(&e.offset.to_le_bytes());
            o.extend_from_slice(e.name.as_bytes());
        }
        let cd_size = u32::try_from(self.out.len())
            .map_err(|_| ZipTooLarge)?
            .saturating_sub(cd_start);
        let count = u16::try_from(self.entries.len()).map_err(|_| ZipTooLarge)?;
        let o = &mut self.out;
        o.extend_from_slice(&0x0605_4b50_u32.to_le_bytes());
        o.extend_from_slice(&0_u16.to_le_bytes());
        o.extend_from_slice(&0_u16.to_le_bytes());
        o.extend_from_slice(&count.to_le_bytes());
        o.extend_from_slice(&count.to_le_bytes());
        o.extend_from_slice(&cd_size.to_le_bytes());
        o.extend_from_slice(&cd_start.to_le_bytes());
        o.extend_from_slice(&0_u16.to_le_bytes());
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([b[i], b[i + 1]])
    }
    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
    }

    #[test]
    fn crc32_matches_reference_values() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn dos_datetime_encodes_utc_fields() {
        // 2026-12-18 08:30:44 UTC
        let (t, d) = dos_datetime(1_797_582_644);
        assert_eq!(d >> 9, 2026 - 1980);
        assert_eq!((d >> 5) & 0xF, 12);
        assert_eq!(d & 0x1F, 18);
        assert_eq!(t >> 11, 8);
        assert_eq!((t >> 5) & 0x3F, 30);
        assert_eq!((t & 0x1F) * 2, 44);
        assert_eq!(dos_datetime(0), (0, 33));
    }

    #[test]
    fn archive_has_valid_structure_and_reads_back() {
        let mut z = ZipBuilder::new(1_797_582_644);
        z.add("info.txt", b"merhaba").unwrap();
        z.add("logs/cova-2026-12-18.log", "satır ğ\n".as_bytes())
            .unwrap();
        z.add("../../kaçak/x", b"").unwrap();
        let bytes = z.finish().unwrap();

        // Sondaki dizin sonu kaydı.
        let eocd = bytes.len() - 22;
        assert_eq!(u32_at(&bytes, eocd), 0x0605_4b50);
        assert_eq!(u16_at(&bytes, eocd + 10), 3);
        let cd_size = u32_at(&bytes, eocd + 12) as usize;
        let cd_start = u32_at(&bytes, eocd + 16) as usize;
        assert_eq!(cd_start + cd_size, eocd);

        // Merkezi dizini yürü, her yerel başlığın verisini ve CRC'sini doğrula.
        let mut p = cd_start;
        let mut names = Vec::new();
        for _ in 0..3 {
            assert_eq!(u32_at(&bytes, p), 0x0201_4b50);
            let crc = u32_at(&bytes, p + 16);
            let size = u32_at(&bytes, p + 20) as usize;
            let name_len = u16_at(&bytes, p + 28) as usize;
            let offset = u32_at(&bytes, p + 42) as usize;
            let name = String::from_utf8(bytes[p + 46..p + 46 + name_len].to_vec()).unwrap();
            assert_eq!(u32_at(&bytes, offset), 0x0403_4b50);
            let local_name_len = u16_at(&bytes, offset + 26) as usize;
            let data_at = offset + 30 + local_name_len;
            assert_eq!(crc32(&bytes[data_at..data_at + size]), crc);
            names.push(name);
            p += 46 + name_len;
        }
        assert_eq!(names, ["info.txt", "logs/cova-2026-12-18.log", "kaçak/x"]);
    }
}
