//! Kamera, ready for what is to be taken.

use super::{App, page};

pub const CAMERA: App = App {
    bundle_id: "com.apple.camera",
    pages: &[
        page(&["Ön Kamera", "Selfie Kamerası", "Selfie Modu"], "camera://configuration?capturemode=photo&capturedevice=front"),
        page(&["Arka Kamera"], "camera://configuration?capturemode=photo&capturedevice=back"),
        page(&["Video Kamerası", "Video Modu"], "camera://configuration?capturemode=video&capturedevice=back"),
    ],
};
