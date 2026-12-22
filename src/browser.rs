//! Run a frame per browser repaint. SDL owns the canvas and input events.
type Frame = Box<dyn FnMut() -> Result<bool, String>>;
extern "C" {
    fn emscripten_set_main_loop_arg(
        callback: extern "C" fn(*mut std::ffi::c_void),
        arg: *mut std::ffi::c_void,
        fps: i32,
        simulate_infinite_loop: i32,
    );
}
extern "C" fn repaint(frame: *mut std::ffi::c_void) {
    // The browser holds the callback for the lifetime of this page.
    unsafe {
        (*frame.cast::<Frame>())().expect("browser frame");
    }
}
pub fn run(frame: Frame) {
    unsafe { emscripten_set_main_loop_arg(repaint, Box::into_raw(Box::new(frame)).cast(), 0, 0) }
}
