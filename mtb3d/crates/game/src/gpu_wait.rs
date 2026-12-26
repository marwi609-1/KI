//! Fragt, ob die Grafikkarte alle bisherigen Befehle ausgeführt hat.
//!
//! Der Browser zeichnet in einem eigenen Prozess. Unter Windows übersetzt er manche Shader erst
//! dort beim ersten Zeichnen, während das Spiel scheinbar flüssig weiterläuft. Nur eine
//! Markierung in der Befehlskette (Fence) zeigt, wann er wirklich fertig ist.

#[cfg(target_arch = "wasm32")]
pub fn finished() -> bool {
    use std::cell::RefCell;

    use wasm_bindgen::JsCast;
    use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlSync};

    thread_local! {
        static FENCE: RefCell<Option<WebGlSync>> = const { RefCell::new(None) };
    }

    // Liefert denselben Kontext, den Bevy benutzt.
    let context = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("game"))
        .and_then(|e| e.dyn_into::<HtmlCanvasElement>().ok())
        .and_then(|c| c.get_context("webgl2").ok().flatten())
        .and_then(|c| c.dyn_into::<Gl>().ok());
    let Some(gl) = context else { return true };

    FENCE.with_borrow_mut(|fence| match fence {
        None => {
            *fence = gl.fence_sync(Gl::SYNC_GPU_COMMANDS_COMPLETE, 0);
            gl.flush();
            fence.is_none()
        }
        Some(sync) => {
            let status = gl.get_sync_parameter(sync, Gl::SYNC_STATUS).as_f64();
            let done = status == Some(f64::from(Gl::SIGNALED));
            if done {
                gl.delete_sync(Some(sync));
                *fence = None;
            }
            done
        }
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn finished() -> bool {
    true
}
