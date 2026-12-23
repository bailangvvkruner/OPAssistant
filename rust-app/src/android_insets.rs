use android_activity::AndroidApp;
use jni::{jni_sig, jni_str, objects::JObject, JValue, JavaVM};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InsetsPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    /// Height of the on-screen keyboard (IME) in physical pixels.
    pub ime: i32,
}

/// Query the Android window insets (status bar + navigation bar + display
/// cutout) in physical pixels. NativeActivity draws edge-to-edge, so these are
/// needed to keep the header, bottom tab bar, dialogs and keyboard out of the
/// system bar / notch regions.
pub fn query_insets(app: &AndroidApp) -> InsetsPx {
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let raw_activity = app.activity_as_ptr() as jni::sys::jobject;
    match vm.attach_current_thread(|env| -> Result<InsetsPx, jni::errors::Error> {
        // The Activity pointer is an unowned global reference; JObject does not
        // take ownership or delete it on drop.
        let activity = unsafe { JObject::from_raw(env, raw_activity) };
        let window = env
            .call_method(
                &activity,
                jni_str!("getWindow"),
                jni_sig!("()Landroid/view/Window;"),
                &[],
            )?
            .l()?;
        if window.as_raw().is_null() {
            return Ok(InsetsPx::default());
        }
        let decor = env
            .call_method(
                &window,
                jni_str!("getDecorView"),
                jni_sig!("()Landroid/view/View;"),
                &[],
            )?
            .l()?;
        if decor.as_raw().is_null() {
            return Ok(InsetsPx::default());
        }
        let sdk_class = env.find_class(jni_str!("android/os/Build$VERSION"))?;
        let sdk = env
            .get_static_field(&sdk_class, jni_str!("SDK_INT"), jni_sig!("I"))?
            .i()?;
        let root = env
            .call_method(
                &decor,
                jni_str!("getRootWindowInsets"),
                jni_sig!("()Landroid/view/WindowInsets;"),
                &[],
            )?
            .l()?;
        if root.as_raw().is_null() {
            return Ok(InsetsPx::default());
        }

        let mut out = InsetsPx::default();
        if sdk >= 30 {
            let type_class = env.find_class(jni_str!("android/view/WindowInsets$Type"))?;
            let system_bars = env
                .call_static_method(
                    &type_class,
                    jni_str!("systemBars"),
                    jni_sig!("()I"),
                    &[],
                )?
                .i()?;
            let cutout = env
                .call_static_method(
                    &type_class,
                    jni_str!("displayCutout"),
                    jni_sig!("()I"),
                    &[],
                )?
                .i()?;
            let insets = env
                .call_method(
                    &root,
                    jni_str!("getInsets"),
                    jni_sig!("(I)Landroid/graphics/Insets;"),
                    &[JValue::Int(system_bars | cutout)],
                )?
                .l()?;
            if !insets.as_raw().is_null() {
                out.left = env
                    .get_field(&insets, jni_str!("left"), jni_sig!("I"))?
                    .i()?;
                out.top = env
                    .get_field(&insets, jni_str!("top"), jni_sig!("I"))?
                    .i()?;
                out.right = env
                    .get_field(&insets, jni_str!("right"), jni_sig!("I"))?
                    .i()?;
                out.bottom = env
                    .get_field(&insets, jni_str!("bottom"), jni_sig!("I"))?
                    .i()?;
            }
            let ime_type = env
                .call_static_method(&type_class, jni_str!("ime"), jni_sig!("()I"), &[])?
                .i()?;
            let ime_insets = env
                .call_method(
                    &root,
                    jni_str!("getInsets"),
                    jni_sig!("(I)Landroid/graphics/Insets;"),
                    &[JValue::Int(ime_type)],
                )?
                .l()?;
            if !ime_insets.as_raw().is_null() {
                out.ime = env
                    .get_field(&ime_insets, jni_str!("bottom"), jni_sig!("I"))?
                    .i()?;
            }
        } else {
            out.left = env
                .call_method(
                    &root,
                    jni_str!("getSystemWindowInsetLeft"),
                    jni_sig!("()I"),
                    &[],
                )?
                .i()?;
            out.top = env
                .call_method(
                    &root,
                    jni_str!("getSystemWindowInsetTop"),
                    jni_sig!("()I"),
                    &[],
                )?
                .i()?;
            out.right = env
                .call_method(
                    &root,
                    jni_str!("getSystemWindowInsetRight"),
                    jni_sig!("()I"),
                    &[],
                )?
                .i()?;
            out.bottom = env
                .call_method(
                    &root,
                    jni_str!("getSystemWindowInsetBottom"),
                    jni_sig!("()I"),
                    &[],
                )?
                .i()?;
            if sdk >= 28 {
                let cutout = env
                    .call_method(
                        &root,
                        jni_str!("getDisplayCutout"),
                        jni_sig!("()Landroid/view/DisplayCutout;"),
                        &[],
                    )?
                    .l()?;
                if !cutout.as_raw().is_null() {
                    let gl = env
                        .call_method(
                            &cutout,
                            jni_str!("getSafeInsetLeft"),
                            jni_sig!("()I"),
                            &[],
                        )?
                        .i()?;
                    let gt = env
                        .call_method(
                            &cutout,
                            jni_str!("getSafeInsetTop"),
                            jni_sig!("()I"),
                            &[],
                        )?
                        .i()?;
                    let gr = env
                        .call_method(
                            &cutout,
                            jni_str!("getSafeInsetRight"),
                            jni_sig!("()I"),
                            &[],
                        )?
                        .i()?;
                    let gb = env
                        .call_method(
                            &cutout,
                            jni_str!("getSafeInsetBottom"),
                            jni_sig!("()I"),
                            &[],
                        )?
                        .i()?;
                    out.left = out.left.max(gl);
                    out.top = out.top.max(gt);
                    out.right = out.right.max(gr);
                    out.bottom = out.bottom.max(gb);
                }
            }
            if sdk >= 28 {
                let stable_bottom = env
                    .call_method(
                        &root,
                        jni_str!("getStableInsetBottom"),
                        jni_sig!("()I"),
                        &[],
                    )?
                    .i()?;
                out.ime = (out.bottom - stable_bottom).max(0);
            }
        }
        Ok(out)
    }) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("Failed to query Android window insets: {e}");
            InsetsPx::default()
        }
    }
}
