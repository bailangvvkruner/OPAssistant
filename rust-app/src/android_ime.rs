use android_activity::AndroidApp;
use jni::{
    errors::Result as JniResult,
    jni_sig, jni_str,
    objects::{Global, JClass, JObject, JString},
    JavaVM, JValue,
};
use std::time::{Duration, Instant};

use crate::app::{FormField, Modal, OpApp};

/// Bridge between the Rust UI and the Android system keyboard (IME).
///
/// egui/eframe on `android-native-activity` receives hardware key events, but
/// Android's on-screen keyboard delivers text through an `InputConnection`
/// attached to an editable `View`. The Java `ImeBridge` owns a tiny transparent
/// `EditText` on the Activity's UI thread; Rust focuses it when a form field is
/// tapped, shows the user's own keyboard, and polls its text back into the Rust
/// form state.
pub struct AndroidIme {
    android: AndroidApp,
    bridge: Option<Global<JObject<'static>>>,
    last_field: Option<FormField>,
    last_seq: u64,
    last_text: String,
    want_show: bool,
    last_show_attempt: Instant,
    show_attempts: u32,
}

impl AndroidIme {
    pub fn new(android: AndroidApp) -> Self {
        Self {
            android,
            bridge: None,
            last_field: None,
            last_seq: 0,
            last_text: String::new(),
            want_show: false,
            last_show_attempt: Instant::now(),
            show_attempts: 0,
        }
    }

    pub fn sync(&mut self, app: &mut OpApp, ctx: &egui::Context, ime_px: i32) {
        let active = app.active_form_field();
        let seq = match &app.modal {
            Modal::DeviceForm(m) => m.focus_seq,
            _ => 0,
        };
        let mut repaint = false;

        if active != self.last_field {
            if let Some(field) = active {
                if self.ensure_bridge() {
                    let value = app.form_field_value(field);
                    self.apply_field(field, &value);
                    self.last_field = Some(field);
                    self.last_seq = seq;
                    self.last_text = value;
                    self.want_show = true;
                    self.show_attempts = 0;
                    self.last_show_attempt = Instant::now() - Duration::from_secs(1);
                    repaint = true;
                    log::info!("Android IME focused field {field:?}");
                }
            } else {
                if self.bridge.is_some() && self.last_field.is_some() {
                    self.hide_view();
                }
                self.last_field = None;
                self.last_seq = seq;
                self.last_text.clear();
                self.want_show = false;
                repaint = true;
            }
        } else if let Some(field) = active {
            if self.bridge.is_none() && !self.ensure_bridge() {
                return;
            }
            if seq != self.last_seq {
                // The same field was tapped again after the keyboard was
                // dismissed: refocus and reopen the IME without resetting the
                // caret/cursor.
                self.last_seq = seq;
                self.request_focus_and_show();
                self.want_show = true;
                self.show_attempts = 0;
                self.last_show_attempt = Instant::now() - Duration::from_secs(1);
            }

            if let Some(current) = self.read_text() {
                if current != self.last_text {
                    let clean = crate::app::sanitize_form_field(field, &current);
                    if clean != current {
                        self.set_text(&clean);
                    }
                    self.last_text = clean.clone();
                    app.set_form_field_text(field, &clean);
                    repaint = true;
                    ctx.request_repaint();
                } else {
                    let app_val = app.form_field_value(field);
                    if app_val != self.last_text {
                        // Text was changed from a hardware keyboard event in egui.
                        self.set_text(&app_val);
                        self.last_text = app_val;
                    }
                }
            }

            if ime_px > 0 {
                self.want_show = false;
            } else if self.want_show
                && self.last_show_attempt.elapsed() > Duration::from_millis(150)
            {
                self.last_show_attempt = Instant::now();
                self.show_attempts += 1;
                if self.show_attempts <= 25 {
                    self.request_focus_and_show();
                } else {
                    self.want_show = false;
                    log::warn!("Android IME did not report visible insets after retries");
                }
            }
        }

        if repaint {
            ctx.request_repaint();
        }
    }

    fn ensure_bridge(&mut self) -> bool {
        if self.bridge.is_some() {
            return true;
        }
        let android = self.android.clone();
        let vm = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
        let raw_activity = android.activity_as_ptr() as jni::sys::jobject;
        let res = vm.attach_current_thread(|env| -> JniResult<Global<JObject<'static>>> {
            let activity = unsafe { JObject::from_raw(env, raw_activity) };
            // FindClass from a natively attached thread uses the bootstrap
            // class loader, so resolve our DEX class through the Activity's
            // application class loader instead.
            let loader = env
                .call_method(
                    &activity,
                    jni_str!("getClassLoader"),
                    jni_sig!("()Ljava/lang/ClassLoader;"),
                    &[],
                )?
                .l()?;
            let class_name = env.new_string("com.bailangvvkruner.opassistant.ImeBridge")?;
            let class_obj = env
                .call_method(
                    &loader,
                    jni_str!("loadClass"),
                    jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
                    &[JValue::Object(&class_name)],
                )?
                .l()?;
            let class = env.cast_local::<JClass>(class_obj)?;
            let bridge = env.new_object(
                &class,
                jni_sig!("(Landroid/app/Activity;)V"),
                &[JValue::Object(&activity)],
            )?;
            env.new_global_ref(&bridge)
        });

        match res {
            Ok(bridge) => {
                self.bridge = Some(bridge);
                log::info!("Android IME Java bridge created");
                true
            }
            Err(err) => {
                log::warn!("Failed to create Android IME bridge: {err:?}");
                false
            }
        }
    }

    fn with_bridge<T>(&self, f: impl FnOnce(&mut jni::Env<'_>, &JObject<'_>) -> JniResult<T>) -> Option<T> {
        let bridge = self.bridge.as_ref()?;
        let android = self.android.clone();
        let vm = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
        match vm.attach_current_thread(|env| -> JniResult<T> { f(env, bridge.as_obj()) }) {
            Ok(v) => Some(v),
            Err(err) => {
                log::warn!("Android IME JNI call failed: {err:?}");
                None
            }
        }
    }

    fn input_type_for(field: FormField) -> i32 {
        match field {
            FormField::Port => 0x0000_0002, // TYPE_CLASS_NUMBER
            FormField::Password => 0x0000_0001 | 0x0000_0080, // text + password
            FormField::Host => 0x0000_0001 | 0x0000_0010 | 0x0008_0000, // text + URI + no suggestions
            FormField::Username => 0x0000_0001 | 0x0008_0000,
            FormField::Name => 0x0000_0001,
        }
    }

    fn apply_field(&self, field: FormField, value: &str) {
        const IME_ACTION_DONE: i32 = 6;
        const IME_FLAG_NO_EXTRACT_UI: i32 = 0x1000_0000;
        const IME_FLAG_NO_FULLSCREEN: i32 = 0x0200_0000;
        let ime_options = IME_ACTION_DONE | IME_FLAG_NO_EXTRACT_UI | IME_FLAG_NO_FULLSCREEN;
        let _ = self.with_bridge(|env, bridge| {
            let jstr = JString::from_str(env, value)?;
            env.call_method(
                bridge,
                jni_str!("focus"),
                jni_sig!("(IILjava/lang/String;)V"),
                &[
                    JValue::Int(Self::input_type_for(field)),
                    JValue::Int(ime_options),
                    JValue::Object(&jstr),
                ],
            )?;
            Ok(())
        });
    }

    fn set_text(&self, value: &str) {
        let _ = self.with_bridge(|env, bridge| {
            let jstr = JString::from_str(env, value)?;
            env.call_method(
                bridge,
                jni_str!("setText"),
                jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&jstr)],
            )?;
            Ok(())
        });
    }

    fn read_text(&self) -> Option<String> {
        self.with_bridge(|env, bridge| {
            let s_obj = env
                .call_method(
                    bridge,
                    jni_str!("getText"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            if s_obj.as_raw().is_null() {
                return Ok(String::new());
            }
            let jstr = env.cast_local::<JString>(s_obj)?;
            jstr.try_to_string(env)
        })
    }

    fn request_focus_and_show(&self) {
        self.show_soft_input();
    }

    fn show_soft_input(&self) {
        let _ = self.with_bridge(|env, bridge| {
            env.call_method(bridge, jni_str!("show"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }

    fn hide_view(&self) {
        let _ = self.with_bridge(|env, bridge| {
            env.call_method(bridge, jni_str!("hide"), jni_sig!("()V"), &[])?;
            Ok(())
        });
    }
}
