//! Windows masaüstü bildirimi (Aşama 2): AI limiti ve 5 saatlik yenilenme.
//!
//! `ToastNotificationManager` paketlenmemiş bir uygulamada yalnızca Başlat
//! menüsü kısayolunda kayıtlı bir AppUserModelID ile çalışır. Tauri'nin MSI/NSIS
//! kurulumu kısayolu uygulama kimliğiyle (`app.cova.desktop`) oluşturur; kurulumsuz
//! çalışan bir test exe'sinde Windows bildirimi sessizce göstermeyebilir.

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::core::HSTRING;

use crate::error::PlatformError;

/// Uygulamanın AppUserModelID'si (tauri.conf.json `identifier`).
pub const APP_USER_MODEL_ID: &str = "app.cova.desktop";

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Başlık ve gövdeyle basit bir ToastGeneric bildirimi gösterir.
pub fn show_toast(title: &str, body: &str) -> Result<(), PlatformError> {
    let xml = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    );
    let run = || -> windows::core::Result<()> {
        let doc = XmlDocument::new()?;
        doc.LoadXml(&HSTRING::from(xml.as_str()))?;
        let toast = ToastNotification::CreateToastNotification(&doc)?;
        let notifier =
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))?;
        notifier.Show(&toast)
    };
    run().map_err(|e| PlatformError::Os(format!("bildirim gösterilemedi: {e}")))
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn escapes_xml() {
        assert_eq!(escape("a<b & \"c\"\n"), "a&lt;b &amp; &quot;c&quot;");
    }
}
