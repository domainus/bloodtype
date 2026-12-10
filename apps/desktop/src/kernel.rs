//! Builds the kernel: every feature registers here, once. `scripts/new-feature.sh feature <id>`
//! adds its line.

use rycast_kernel::{Kernel, KernelBuilder};

use crate::App;

pub fn build() -> Kernel<App> {
    let mut b = KernelBuilder::<App>::new();
    b.with_feature(&crate::shell::commands::ShellFeature);
    b.with_feature(&crate::settings::SettingsFeature);
    b.with_feature(&crate::camera::CameraFeature);
    b.with_feature(&crate::files::FilesFeature);
    b.with_feature(&crate::calc::CalcFeature);
    b.with_feature(&crate::ai::AiFeature);
    b.with_feature(&crate::images::ImagesFeature);
    b.with_feature(&crate::theme::ThemeFeature);
    b.with_feature(&crate::launcher::form::FormsFeature);
    b.with_feature(&crate::shell::hud::HudFeature);
    b.build()
}
