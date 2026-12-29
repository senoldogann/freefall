//! Kamera, ready for what is to be taken.

use super::{App, page};

pub const CAMERA: App = App {
    bundle_id: "com.apple.camera",
    pages: &[
        page(&["Ön Kamera", "Selfie Kamerası", "Selfie Modu"], &["Front Camera", "Selfie Camera"], "camera://configuration?capturemode=photo&capturedevice=front"),
        page(&["Arka Kamera"], &["Back Camera", "Rear Camera"], "camera://configuration?capturemode=photo&capturedevice=back"),
        page(&["Video Kamerası", "Video Modu"], &["Video Camera", "Video Mode"], "camera://configuration?capturemode=video&capturedevice=back"),
    ],
};
