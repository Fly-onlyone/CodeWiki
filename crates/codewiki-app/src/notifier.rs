//! Windows notifications the app sends itself, from a thread of its own.
//!
//! GPUI sends a notification on the app's thread, inside an update of the
//! app. The call waits for Windows, and while it waits Windows delivers the
//! messages of the app's window. A window on screen is then asked to draw in
//! the middle of the update, cannot, and GPUI logs an error for each frame it
//! had to skip (seen on 2026-11-29: nine `RefCell already borrowed` errors
//! for one notification). A window that is hidden or minimized draws
//! nothing, so GPUI's way is sound there, and `notify_user` keeps it for
//! those.
//!
//! News that comes while the window is on screen behind another window
//! needs a notification too, and gets it from here. The thread has no
//! window: while it waits for Windows, nothing is delivered to anyone. It
//! owns everything of Windows it makes, and a click comes back through the
//! function given to [`Sender::start`], on a thread of Windows' own.
//!
//! What it shows is what GPUI shows (`system_notifications.rs` of
//! `gpui-pre-windows`): the same content and the same tag for a notice, so
//! a notification sent one way takes the place of one sent the other way.
//! The app's name and icon above it are the registry's, which
//! `identity::register` writes; a notifier made by id needs nothing else.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::sync::{Arc, mpsc};

use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
    ToastNotifier,
};
use windows::core::{HSTRING, IInspectable, Interface as _};

use crate::toasts::{ACTION_ID, Notice};

/// The most notifications kept to hear a click on: Windows tells a click
/// only to a notification the app still holds.
const MAX_HELD: usize = 8;

/// What a click on a notification is told to: the key of its notice, and the
/// id of its button, `None` for a click on its body.
type Clicked = Arc<dyn Fn(String, Option<String>) + Send + Sync>;

/// One notification to show.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Job {
    key: String,
    title: String,
    body: String,
    /// The label of its one button.
    action: Option<String>,
}

impl Job {
    fn of(notice: &Notice) -> Self {
        Self {
            key: notice.key.clone(),
            title: notice.title.clone(),
            body: notice.body.clone().unwrap_or_default(),
            action: notice.action.as_ref().map(|(label, _)| label.clone()),
        }
    }
}

/// The way to the thread that shows notifications.
pub struct Sender(mpsc::Sender<Job>);

impl Sender {
    /// Start the thread. `app_id` is the id Windows knows the app by, and
    /// `clicked` hears each click: it runs on a thread of Windows' own, so it
    /// may only pass the click on. `None` when no thread could be started.
    pub fn start(
        app_id: &'static str,
        clicked: impl Fn(String, Option<String>) + Send + Sync + 'static,
    ) -> Option<Self> {
        let (jobs, inbox) = mpsc::channel();
        let clicked: Clicked = Arc::new(clicked);
        std::thread::Builder::new()
            .name("notifications".into())
            .spawn(move || run(app_id, &inbox, &clicked))
            .ok()?;
        Some(Self(jobs))
    }

    /// Show `notice` as a Windows notification, soon. False when the thread
    /// is gone. What Windows makes of it is in the log.
    pub fn show(&self, notice: &Notice) -> bool {
        self.0.send(Job::of(notice)).is_ok()
    }
}

/// Show each notification that is asked for, until the [`Sender`] is gone.
fn run(app_id: &str, inbox: &mpsc::Receiver<Job>, clicked: &Clicked) {
    let mut notifier = None;
    // Newest last. Dropping a notification Windows still shows only ends
    // what a click on it does.
    let mut held: Vec<(String, ToastNotification)> = Vec::new();
    for job in inbox {
        match show(app_id, &mut notifier, &mut held, &job, clicked) {
            Ok(()) => log::debug!("Windows took the notification {}", job.key),
            Err(error) => log::warn!(
                "could not show the Windows notification {}: {error}",
                job.key
            ),
        }
    }
}

fn show(
    app_id: &str,
    notifier: &mut Option<ToastNotifier>,
    held: &mut Vec<(String, ToastNotification)>,
    job: &Job,
    clicked: &Clicked,
) -> windows::core::Result<()> {
    let notifier = match notifier {
        Some(notifier) => notifier.clone(),
        None => {
            let made = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))?;
            // Said once: the user may have turned the app's notifications
            // off, and then showing one succeeds and nothing appears.
            match made.Setting() {
                Ok(NotificationSetting::Enabled) => {}
                Ok(setting) => log::warn!(
                    "Windows does not show this app's notifications (setting {})",
                    setting.0
                ),
                Err(error) => log::debug!("the notification setting is unknown: {error}"),
            }
            notifier.insert(made).clone()
        }
    };

    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(toast_xml(
        &job.title,
        &job.body,
        job.action.as_deref(),
    )))?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    toast.SetTag(&HSTRING::from(windows_tag(&job.key)))?;

    let (key, clicked) = (job.key.clone(), clicked.clone());
    toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
        move |_sender, arguments| {
            let button = arguments
                .as_ref()
                .and_then(|arguments| arguments.cast::<ToastActivatedEventArgs>().ok())
                .and_then(|arguments| arguments.Arguments().ok())
                .filter(|arguments| !arguments.is_empty())
                .map(|arguments| arguments.to_string_lossy());
            clicked(key.clone(), button);
            Ok(())
        },
    ))?;

    if let Some(at) = held.iter().position(|(key, _)| *key == job.key) {
        let (_, previous) = held.remove(at);
        // It may be gone already; the new one shows either way.
        let _ = notifier.Hide(&previous);
    }
    notifier.Show(&toast)?;
    held.push((job.key.clone(), toast));
    if held.len() > MAX_HELD {
        held.remove(0);
    }
    Ok(())
}

/// The tag Windows knows the notification of the notice `key` by. Windows
/// takes at most 64 characters, so the key is hashed, as GPUI hashes it: a
/// notification sent either way has the same tag and replaces the other.
fn windows_tag(key: &str) -> String {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The content of a notification, as Windows reads it: the title, the body
/// (empty when there is none), the one button when the notice has an action,
/// and no sound.
fn toast_xml(title: &str, body: &str, action: Option<&str>) -> String {
    let mut xml = String::from(r#"<toast><visual><binding template="ToastGeneric">"#);
    for text in [title, body] {
        xml.push_str("<text>");
        xml.push_str(&escape(text));
        xml.push_str("</text>");
    }
    xml.push_str("</binding></visual>");
    if let Some(label) = action {
        xml.push_str(&format!(
            r#"<actions><action content="{}" arguments="{ACTION_ID}"/></actions>"#,
            escape(label)
        ));
    }
    xml.push_str(r#"<audio silent="true"/></toast>"#);
    xml
}

/// `text` as it stands in XML, between tags or in an attribute. A character
/// XML does not allow is left out: a document with one is refused whole.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Action;
    use crate::mui::feedback::Tone;
    use crate::toasts::Topic;

    #[test]
    fn a_notification_holds_the_title_the_body_and_no_sound() {
        assert_eq!(
            toast_xml("2 new reviews in demo", "", None),
            r#"<toast><visual><binding template="ToastGeneric"><text>2 new reviews in demo</text><text></text></binding></visual><audio silent="true"/></toast>"#
        );
        let with_body = toast_xml("Title", "A body.", None);
        assert!(with_body.contains("<text>Title</text><text>A body.</text>"));
        assert!(!with_body.contains("<actions>"));
    }

    #[test]
    fn an_action_is_the_one_button_with_the_id_a_click_is_routed_by() {
        let xml = toast_xml("1 new review in demo", "", Some("Open review"));
        assert!(
            xml.contains(
                r#"<actions><action content="Open review" arguments="action"/></actions>"#
            ),
            "{xml}"
        );
        // The id is the one `Toasts::route` knows.
        assert_eq!(ACTION_ID, "action");
        // The button comes after what is shown and before the sound.
        let (visual, actions, audio) = (
            xml.find("</visual>").unwrap(),
            xml.find("<actions>").unwrap(),
            xml.find("<audio").unwrap(),
        );
        assert!(visual < actions && actions < audio);
    }

    /// A repository's name is the user's: it must not break the document.
    #[test]
    fn text_cannot_break_the_document() {
        assert_eq!(
            escape(r#"a<b> & "c" 'd'"#),
            "a&lt;b&gt; &amp; &quot;c&quot; &apos;d&apos;"
        );
        // Characters XML does not allow are left out; the rest stays.
        assert_eq!(escape("a\u{0}b\u{1b}c\td\ne"), "abc\td\ne");
        assert_eq!(escape("Ünï → 日本"), "Ünï → 日本");
        let xml = toast_xml("1 new review in a<b>&c", "", Some(r#"Open "it""#));
        assert!(xml.contains("<text>1 new review in a&lt;b&gt;&amp;c</text>"));
        assert!(xml.contains(r#"content="Open &quot;it&quot;""#));
        assert_eq!(xml.matches("<text>").count(), 2);
    }

    #[test]
    fn a_tag_is_short_and_the_same_for_the_same_notice() {
        let tag = windows_tag("review:codewiki-e48ec587");
        assert_eq!(tag.len(), 16);
        assert!(tag.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(tag, windows_tag("review:codewiki-e48ec587"));
        assert_ne!(tag, windows_tag("review:demo-64c61950"));
        // A long key still fits Windows' 64 characters.
        assert_eq!(windows_tag(&"k".repeat(500)).len(), 16);
    }

    #[test]
    fn a_job_is_what_the_notice_says() {
        let notice = Notice {
            key: "review:r".into(),
            tone: Tone::Info,
            topic: Topic::Review,
            title: "1 new review in r".into(),
            body: None,
            action: Some(("Open review".into(), Action::OpenReview("r".into()))),
            throttle: true,
        };
        assert_eq!(
            Job::of(&notice),
            Job {
                key: "review:r".into(),
                title: "1 new review in r".into(),
                body: String::new(),
                action: Some("Open review".into()),
            }
        );
        let plain = Notice {
            body: Some("More.".into()),
            action: None,
            ..notice
        };
        let job = Job::of(&plain);
        assert_eq!((job.body.as_str(), job.action), ("More.", None));
    }
}
