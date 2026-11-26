//! Web entrypoint and glue for the spacecurve GUI compiled to WebAssembly.
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use web_sys::{HtmlCanvasElement, UrlSearchParams, window};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
/// Launch the spacecurve GUI inside the existing canvas element when running on
/// the web.
pub async fn run() {
    console_error_panic_hook::set_once();

    let dev_mode = query_flag("dev");
    let include_experimental = dev_mode || query_flag("experimental");

    let web_options = eframe::WebOptions::default();
    // Obtain the canvas element by id from the DOM.
    let document = window()
        .and_then(|w| w.document())
        .expect("document not available");
    let canvas = document
        .get_element_by_id("bevy")
        .expect("canvas with id 'bevy' not found")
        .dyn_into::<HtmlCanvasElement>()
        .expect("element is not a canvas");

    let gui_options = scurve_gui::GuiOptions {
        include_experimental_curves: include_experimental,
        show_dev_overlay: dev_mode,
        ..Default::default()
    };

    eframe::WebRunner::new()
        .start(
            canvas,
            web_options,
            Box::new(move |cc| {
                Ok(Box::new(scurve_gui::ScurveApp::with_options(
                    cc,
                    gui_options,
                )))
            }),
        )
        .await
        .expect("failed to start eframe web app");
}

#[cfg(target_arch = "wasm32")]
/// Whether the page URL sets the boolean query flag `param`.
fn query_flag(param: &str) -> bool {
    let search = window()
        .map(|w| w.location())
        .and_then(|loc| loc.search().ok())
        .unwrap_or_default();

    let Ok(params) = UrlSearchParams::new_with_str(&search) else {
        return false;
    };
    // A bare flag such as `?dev` counts as set.
    params.get(param).is_some_and(|value| {
        value.is_empty()
            || matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "y" | "on"
            )
    })
}

// The wasm start function launches the app. This empty main satisfies the bin
// target on every platform.
fn main() {}
