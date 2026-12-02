//! Quitting by Command-Q, the app menu or the Dock asks what closing the window asks. macOS asks the app's delegate
//! first, and winit's answers nothing, so those would quit with no question: its class is given the answer.

use std::cell::Cell;

thread_local! {
    /// Whether the app may quit now; false keeps it open, the question shown.
    static ASK: Cell<Option<fn() -> bool>> = const { Cell::new(None) };
}

/// Every later quit by the system's own ways asks `ask` first.
pub fn ask_before_quitting(ask: fn() -> bool) {
    ASK.with(|a| a.set(Some(ask)));
    platform::install();
}

fn asked() -> bool {
    ASK.with(Cell::get).is_none_or(|ask| ask())
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::sel;

    /// `NSTerminateCancel` and `NSTerminateNow`.
    const CANCEL: usize = 0;
    const NOW: usize = 1;

    pub fn install() {
        let Some(mtm) = objc2::MainThreadMarker::new() else { return };
        let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
        let Some(delegate) = app.delegate() else { return };
        let object: &AnyObject = delegate.as_ref();
        answer_on(object.class());
        // AppKit reads what its delegate answers as it is set: set again, it reads this answer too.
        app.setDelegate(Some(&delegate));
    }

    /// `class` answers `applicationShouldTerminate:` by `asked`, unless it answers it already.
    pub(super) fn answer_on(class: &AnyClass) {
        let answer: extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize = should_terminate;
        // SAFETY: the method's types are its encoding's, an unsigned integer for an object and a selector and an object,
        // and a class only gains a method it lacks.
        unsafe {
            let imp = std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize, Imp>(answer);
            objc2::ffi::class_addMethod((class as *const AnyClass).cast_mut(), sel!(applicationShouldTerminate:), imp, c"Q@:@".as_ptr());
        }
    }

    extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        if super::asked() { NOW } else { CANCEL }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use objc2::msg_send;
        use objc2::runtime::{ClassBuilder, NSObject};

        #[test]
        fn a_quit_asked_by_the_system_is_answered_as_the_window_answers() {
            let class = ClassBuilder::new(c"OniQuitProbe", <NSObject as objc2::ClassType>::class()).expect("a class of its own").register();
            let ask = |object: &AnyObject| -> usize { unsafe { msg_send![object, applicationShouldTerminate: std::ptr::null_mut::<AnyObject>()] } };
            let object: objc2::rc::Retained<AnyObject> = unsafe { msg_send![class, new] };
            // Twin: before it is given the answer, the class answers nothing.
            assert!(!class.responds_to(sel!(applicationShouldTerminate:)));
            answer_on(class);
            super::super::ASK.with(|a| a.set(Some(|| false)));
            assert_eq!(ask(&object), CANCEL, "a question to answer keeps the app open");
            super::super::ASK.with(|a| a.set(Some(|| true)));
            assert_eq!(ask(&object), NOW, "nothing to ask lets it quit at once");
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    /// Elsewhere the window's close is every way out.
    pub fn install() {}
}
