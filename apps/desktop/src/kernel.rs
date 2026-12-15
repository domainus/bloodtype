//! Builds the kernel: every feature registers here, once. `scripts/new-feature.sh feature <id>`
//! adds its line.

use rycast_kernel::{Kernel, KernelBuilder};

use crate::App;

pub fn build() -> Kernel<App> {
    let mut b = KernelBuilder::<App>::new();
    b.with_feature(&crate::shell::commands::ShellFeature);
    b.with_feature(&crate::surfaces::settings::SettingsFeature);
    b.with_feature(&crate::surfaces::camera::CameraFeature);
    b.with_feature(&crate::surfaces::file_search::FilesFeature);
    b.with_feature(&crate::surfaces::calculator::CalcFeature);
    b.with_feature(&crate::surfaces::quick_ai::AiFeature);
    b.with_feature(&crate::images::ImagesFeature);
    b.with_feature(&crate::theme::ThemeFeature);
    b.with_feature(&crate::launcher::form::FormsFeature);
    b.with_feature(&crate::shell::hud::HudFeature);
    b.with_feature(&crate::shell::banner::BannerFeature);
    b.with_feature(&crate::surfaces::welcome::WelcomeFeature);
    b.with_feature(&crate::surfaces::hyper_key::HyperKeyFeature);
    b.with_feature(&crate::surfaces::window_position::WindowPositionFeature);
    b.build()
}
