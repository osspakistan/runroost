//! The Runroost window. All the work happens in `runroost-core`; this shows it.
//!
//! Only GTK 4.6 and libadwaita 1.0 API is used, so it builds on Ubuntu 22.04.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use relm4::adw::prelude::*;
use relm4::gtk::{gdk, gio, glib};
use relm4::prelude::*;
use relm4::{MessageBroker, adw, gtk};
use runroost_core::{AppImage, External, Installed, Layout, Outcome, Payload, Scan};

const APP_ID: &str = "io.github.osspakistan.Runroost";

static BROKER: MessageBroker<Msg> = MessageBroker::new();

#[derive(Debug)]
enum Msg {
    Browse,
    Open(PathBuf),
    Cancel,
    Install,
    InstallSelf,
    Rescan,
    AskRemove(Installed),
    Remove(String),
    AskTrash(External),
    Trash(External),
}

#[derive(Debug)]
enum Done {
    Inspected(runroost_core::Result<AppImage>, Vec<External>),
    Installed(runroost_core::Result<Outcome>),
    Scanned(Vec<External>),
    /// Runroost's own AppImage, when it is running from one.
    OwnAppImage(Option<AppImage>),
}

struct App {
    layout: Layout,
    scan: Scan,
    /// The app on the preview page.
    pending: Option<AppImage>,
    busy: bool,
    own: Option<AppImage>,
    /// The "Install Runroost" card and its button.
    offer: adw::PreferencesGroup,
    offer_button: gtk::Button,
    /// Held so the file chooser is not dropped while it is open.
    chooser: Option<gtk::FileChooserNative>,
    rows: Vec<adw::ActionRow>,
    other_rows: Vec<adw::ActionRow>,
    views: adw::ViewStack,
    others: adw::PreferencesGroup,
    empty: gtk::Label,

    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    stack: gtk::Stack,
    installed: adw::PreferencesGroup,
    icon: gtk::Image,
    name: gtk::Label,
    version: gtk::Label,
    note: gtk::Label,
    install: gtk::Button,
    progress: gtk::Label,
}

impl Component for App {
    type Init = (Layout, Scan);
    type Input = Msg;
    type Output = ();
    type CommandOutput = Done;
    type Root = adw::ApplicationWindow;
    type Widgets = ();

    fn init_root() -> Self::Root {
        adw::ApplicationWindow::builder()
            .title("Runroost")
            .default_width(520)
            .default_height(600)
            .build()
    }

    fn init(
        (layout, scan): (Layout, Scan),
        window: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let installed = adw::PreferencesGroup::builder()
            .title("Installed with Runroost")
            .build();
        let others = adw::PreferencesGroup::builder()
            .title("Installed another way")
            .description("Removing one of these moves it to the Trash.")
            .build();
        let empty = label(&["dim-label"]);
        empty.set_label("Looking for apps…");
        let (icon, name, version, note, install, progress) = (
            gtk::Image::builder().pixel_size(96).build(),
            label(&["title-1"]),
            label(&["dim-label"]),
            label(&["dim-label"]),
            button("Install", &["suggested-action", "pill"]),
            label(&["title-4"]),
        );

        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .vexpand(true)
            .build();
        let offer = adw::PreferencesGroup::new();
        offer.set_visible(false);
        let offer_button = button("Install Runroost", &["suggested-action"]);
        offer_button.set_valign(gtk::Align::Center);
        let s = sender.clone();
        offer_button.connect_clicked(move |_| s.input(Msg::InstallSelf));
        let row = adw::ActionRow::builder()
            .title("Keep Runroost on this computer")
            .subtitle("Adds it to your app menu")
            .build();
        row.add_suffix(&offer_button);
        offer.add(&row);
        stack.add_named(&home_page(&offer, &sender), Some("home"));

        let cancel = button("Cancel", &["pill"]);
        let s = sender.clone();
        cancel.connect_clicked(move |_| s.input(Msg::Cancel));
        let s = sender.clone();
        install.connect_clicked(move |_| s.input(Msg::Install));
        let actions = gtk::Box::builder()
            .spacing(12)
            .halign(gtk::Align::Center)
            .margin_top(18)
            .build();
        actions.append(&cancel);
        actions.append(&install);
        let preview = column();
        for widget in [
            icon.upcast_ref::<gtk::Widget>(),
            name.upcast_ref(),
            version.upcast_ref(),
            note.upcast_ref(),
            actions.upcast_ref(),
        ] {
            preview.append(widget);
        }
        stack.add_named(&preview, Some("preview"));

        let working = column();
        let spinner = gtk::Spinner::builder()
            .spinning(true)
            .width_request(32)
            .height_request(32)
            .build();
        working.append(&spinner);
        working.append(&progress);
        stack.add_named(&working, Some("busy"));

        let views = adw::ViewStack::new();
        views.set_vexpand(true);
        views
            .add_titled(&stack, Some("install"), "Install")
            .set_icon_name(Some("folder-download-symbolic"));
        views
            .add_titled(
                &apps_page(&empty, &installed, &others),
                Some("apps"),
                "Apps",
            )
            .set_icon_name(Some("view-app-grid-symbolic"));
        let s = sender.clone();
        views.connect_visible_child_name_notify(move |views| {
            if views.visible_child_name().as_deref() == Some("apps") {
                s.input(Msg::Rescan);
            }
        });
        let switcher = adw::ViewSwitcherTitle::new();
        switcher.set_title("Runroost");
        switcher.set_stack(Some(&views));
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&switcher));

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&views));
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(&header);
        content.append(&toasts);
        window.set_content(Some(&content));

        let drop = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let s = sender.clone();
        drop.connect_drop(move |_, value, _, _| {
            let path = value
                .get::<gdk::FileList>()
                .ok()
                .and_then(|list| list.files().first().and_then(|f| f.path()));
            match path {
                Some(path) => {
                    s.input(Msg::Open(path));
                    true
                }
                None => false,
            }
        });
        window.add_controller(drop);

        let mut app = App {
            layout,
            scan,
            other_rows: Vec::new(),
            views,
            others,
            empty,
            pending: None,
            own: None,
            offer,
            offer_button,
            busy: false,
            chooser: None,
            rows: Vec::new(),
            window: window.clone(),
            toasts,
            stack,
            installed,
            icon,
            name,
            version,
            note,
            install,
            progress,
        };
        app.refresh(&sender);
        app.rescan(&sender);
        if let Some(path) = own_appimage(
            std::env::var_os("APPIMAGE"),
            std::env::var_os("APPDIR"),
            std::env::current_exe().ok(),
        ) {
            sender.spawn_oneshot_command(move || {
                Done::OwnAppImage(runroost_core::inspect(&path).ok())
            });
        }
        ComponentParts {
            model: app,
            widgets: (),
        }
    }

    fn update(&mut self, msg: Msg, sender: ComponentSender<Self>, _: &Self::Root) {
        if self.busy {
            return;
        }
        match msg {
            Msg::Browse => self.browse(&sender),
            Msg::Open(path) => {
                self.views.set_visible_child_name("install");
                self.start("Reading…");
                let (scan, layout) = (self.scan.clone(), self.layout.clone());
                sender.spawn_oneshot_command(move || {
                    let inspected = runroost_core::inspect(&path);
                    let others = runroost_core::discover(&scan, &layout).unwrap_or_default();
                    Done::Inspected(inspected, others)
                });
            }
            Msg::Cancel => {
                self.pending = None;
                self.stack.set_visible_child_name("home");
            }
            Msg::Install => {
                let Some(app) = self.pending.take() else {
                    return;
                };
                let layout = self.layout.clone();
                self.start("Installing…");
                sender.spawn_oneshot_command(move || {
                    Done::Installed(runroost_core::install(&app, &layout))
                });
            }
            Msg::InstallSelf => {
                if let Some(app) = self.own.clone() {
                    let layout = self.layout.clone();
                    self.start("Installing Runroost…");
                    sender.spawn_oneshot_command(move || {
                        Done::Installed(runroost_core::install(&app, &layout))
                    });
                }
            }
            Msg::Rescan => self.rescan(&sender),
            Msg::AskRemove(app) => self.confirm_remove(&app, &sender),
            Msg::AskTrash(app) => self.confirm_trash(app, &sender),
            Msg::Trash(app) => {
                match runroost_core::trash_external(&app, &self.scan) {
                    Ok(()) => self.toast(&format!("Moved {} to the Trash", app.name)),
                    Err(e) => self.error("Could not remove the app", &e),
                }
                self.rescan(&sender);
            }
            Msg::Remove(id) => {
                match runroost_core::uninstall(&id, &self.layout) {
                    Ok(app) => self.toast(&format!("Removed {}", app.name)),
                    Err(e) => self.error("Could not remove the app", &e),
                }
                self.refresh(&sender);
            }
        }
    }

    fn update_cmd(&mut self, done: Done, sender: ComponentSender<Self>, _: &Self::Root) {
        if !matches!(done, Done::Scanned(_) | Done::OwnAppImage(_)) {
            self.busy = false;
        }
        match done {
            Done::Scanned(apps) => self.show_others(apps, &sender),
            Done::OwnAppImage(own) => {
                self.own = own;
                self.offer_self();
            }
            Done::Inspected(Ok(app), others) => self.preview(app, &others),
            Done::Inspected(Err(e), _) => {
                self.stack.set_visible_child_name("home");
                self.error("Could not open this file", &e);
            }
            Done::Installed(result) => {
                self.stack.set_visible_child_name("home");
                match result {
                    Ok(done) => {
                        let verb = if done.replaced {
                            "Updated"
                        } else {
                            "Installed"
                        };
                        self.toast(&format!("{verb} {}", done.app.name));
                        self.views.set_visible_child_name("apps");
                    }
                    Err(e) => self.error("Could not install", &e),
                }
                self.refresh(&sender);
            }
        }
    }
}

impl App {
    fn start(&mut self, text: &str) {
        self.busy = true;
        self.progress.set_label(text);
        self.stack.set_visible_child_name("busy");
    }

    fn preview(&mut self, app: AppImage, others: &[External]) {
        let texture = app
            .icon
            .as_ref()
            .and_then(|i| gdk::Texture::from_bytes(&glib::Bytes::from(&i.data[..])).ok());
        match &texture {
            Some(texture) => self.icon.set_paintable(Some(texture)),
            None => self.icon.set_icon_name(Some("application-x-executable")),
        }
        self.name.set_label(&app.name);
        self.version.set_label(&match &app.version {
            Some(v) => format!("Version {v}"),
            None => "Version unknown".into(),
        });
        let mut notes = vec![match app.payload {
            Payload::Squashfs => "Installs for you only".to_string(),
            Payload::Unreadable => {
                "Could not read inside this AppImage, so the name comes from the file name.".into()
            }
        }];
        let older = |installed: &Option<String>| {
            matches!((&app.version, installed),
                (Some(new), Some(old)) if runroost_core::is_older(new, old))
        };
        let mine = self.layout.existing(&app);
        let mut action = match &mine {
            Some(mine) if older(&mine.version) => "Downgrade",
            Some(_) => "Update",
            None => "Install",
        };
        for other in others.iter().filter(|o| o.is_same_app(&app)) {
            let version = match &other.version {
                Some(v) if older(&other.version) => format!("A newer version, {v}, is"),
                Some(v) => format!("Version {v} is"),
                None => "This app is".into(),
            };
            notes.push(format!(
                "{version} already installed at {}. Installing adds a second copy.",
                self.short(&other.path)
            ));
            if mine.is_none() {
                action = "Install Anyway";
            }
        }
        self.note.set_label(&notes.join("\n\n"));
        self.install.set_label(action);
        self.pending = Some(app);
        self.stack.set_visible_child_name("preview");
        self.install.grab_focus();
    }

    fn browse(&mut self, sender: &ComponentSender<Self>) {
        let chooser = gtk::FileChooserNative::new(
            Some("Choose an AppImage"),
            Some(&self.window),
            gtk::FileChooserAction::Open,
            Some("Open"),
            Some("Cancel"),
        );
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("AppImages"));
        filter.add_pattern("*.AppImage");
        filter.add_pattern("*.appimage");
        chooser.add_filter(&filter);
        chooser.set_modal(true);
        let s = sender.clone();
        chooser.connect_response(move |chooser, response| {
            if response == gtk::ResponseType::Accept
                && let Some(path) = chooser.file().and_then(|f| f.path())
            {
                s.input(Msg::Open(path));
            }
        });
        chooser.show();
        self.chooser = Some(chooser);
    }

    /// Shows the card when Runroost is not installed yet, or only an older one.
    fn offer_self(&self) {
        let action = self.own.as_ref().and_then(|own| {
            match self.layout.existing(own).map(|mine| mine.version) {
                None => Some("Install Runroost"),
                Some(old) => match (&old, &own.version) {
                    (Some(old), Some(new)) if runroost_core::is_older(old, new) => {
                        Some("Update Runroost")
                    }
                    _ => None,
                },
            }
        });
        if let Some(action) = action {
            self.offer_button.set_label(action);
        }
        self.offer.set_visible(action.is_some());
    }

    fn rescan(&self, sender: &ComponentSender<Self>) {
        let (scan, layout) = (self.scan.clone(), self.layout.clone());
        sender.spawn_oneshot_command(move || {
            Done::Scanned(runroost_core::discover(&scan, &layout).unwrap_or_default())
        });
    }

    /// `path` with the home folder written as `~`.
    fn short(&self, path: &Path) -> String {
        match path.strip_prefix(&self.scan.home) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        }
    }

    fn show_others(&mut self, apps: Vec<External>, sender: &ComponentSender<Self>) {
        for row in self.other_rows.drain(..) {
            self.others.remove(&row);
        }
        self.others.set_visible(!apps.is_empty());
        self.empty.set_label("No AppImages installed yet.");
        self.empty
            .set_visible(apps.is_empty() && self.rows.is_empty());
        for app in apps {
            let version = app.version.as_deref().map(|v| format!("{v} · "));
            let row = app_row(
                &app.name,
                &format!("{}{}", version.unwrap_or_default(), self.short(&app.path)),
                app.icon.as_deref(),
            );
            if app.system {
                let tag = gtk::Label::builder()
                    .label("All users")
                    .css_classes(["dim-label"])
                    .build();
                row.add_suffix(&tag);
            } else {
                let remove = remove_button(&app.name);
                let s = sender.clone();
                remove.connect_clicked(move |_| s.input(Msg::AskTrash(app.clone())));
                row.add_suffix(&remove);
            }
            self.others.add(&row);
            self.other_rows.push(row);
        }
    }

    fn confirm_trash(&self, app: External, sender: &ComponentSender<Self>) {
        let files: Vec<String> = app.files().map(|f| self.short(f)).collect();
        let text = format!(
            "These files move to the Trash:\n\n{}\n\nThe app's settings and data are kept.",
            files.join("\n")
        );
        let title = format!("Uninstall {}?", app.name);
        let s = sender.clone();
        self.confirm(&title, &text, "Move to Trash", move || {
            s.input(Msg::Trash(app.clone()))
        });
    }

    /// Rebuilds the list of installed apps.
    fn refresh(&mut self, sender: &ComponentSender<Self>) {
        self.offer_self();
        for row in self.rows.drain(..) {
            self.installed.remove(&row);
        }
        let apps = runroost_core::list(&self.layout).unwrap_or_else(|e| {
            self.toast(&e.to_string());
            Vec::new()
        });
        self.installed.set_visible(!apps.is_empty());
        if !apps.is_empty() {
            self.empty.set_visible(false);
        }
        for app in apps {
            let icon = app.icon.as_ref().map(|p| p.to_string_lossy());
            let row = app_row(
                &app.name,
                app.version.as_deref().unwrap_or_default(),
                icon.as_deref(),
            );
            let remove = remove_button(&app.name);
            let s = sender.clone();
            remove.connect_clicked(move |_| s.input(Msg::AskRemove(app.clone())));
            row.add_suffix(&remove);
            self.installed.add(&row);
            self.rows.push(row);
        }
    }

    fn confirm_remove(&self, app: &Installed, sender: &ComponentSender<Self>) {
        let (s, id) = (sender.clone(), app.id.clone());
        self.confirm(
            &format!("Uninstall {}?", app.name),
            "The installed copy and its menu entry are deleted.",
            "Uninstall",
            move || s.input(Msg::Remove(id.clone())),
        );
    }

    fn confirm(&self, title: &str, text: &str, action: &str, then: impl Fn() + 'static) {
        let dialog = gtk::MessageDialog::builder()
            .transient_for(&self.window)
            .modal(true)
            .text(title)
            .secondary_text(text)
            .build();
        dialog.add_button("Cancel", gtk::ResponseType::Cancel);
        dialog
            .add_button(action, gtk::ResponseType::Accept)
            .add_css_class("destructive-action");
        dialog.connect_response(move |dialog, response| {
            if response == gtk::ResponseType::Accept {
                then();
            }
            dialog.close();
        });
        dialog.present();
    }

    fn toast(&self, text: &str) {
        self.toasts
            .add_toast(adw::Toast::new(&glib::markup_escape_text(text)));
    }

    fn error(&self, title: &str, error: &runroost_core::Error) {
        let dialog = gtk::MessageDialog::builder()
            .transient_for(&self.window)
            .modal(true)
            .message_type(gtk::MessageType::Error)
            .buttons(gtk::ButtonsType::Close)
            .text(title)
            .secondary_text(error.to_string())
            .build();
        dialog.connect_response(|dialog, _| dialog.close());
        dialog.present();
    }
}

fn app_row(name: &str, subtitle: &str, icon: Option<&str>) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(name).as_str())
        .subtitle(glib::markup_escape_text(subtitle).as_str())
        .build();
    let image = gtk::Image::builder().pixel_size(32).build();
    match icon {
        Some(path) if path.starts_with('/') => image.set_from_file(Some(path)),
        Some(name) => image.set_icon_name(Some(name)),
        None => image.set_icon_name(Some("application-x-executable")),
    }
    row.add_prefix(&image);
    row
}

fn remove_button(name: &str) -> gtk::Button {
    gtk::Button::builder()
        .icon_name("user-trash-symbolic")
        .tooltip_text(format!("Uninstall {name}"))
        .valign(gtk::Align::Center)
        .css_classes(["flat"])
        .build()
}

fn apps_page(
    empty: &gtk::Label,
    installed: &adw::PreferencesGroup,
    others: &adw::PreferencesGroup,
) -> gtk::Widget {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 24);
    page.append(empty);
    page.append(installed);
    page.append(others);
    others.set_visible(false);
    scrolled(&page)
}

fn scrolled(page: &gtk::Box) -> gtk::Widget {
    page.set_margin_top(12);
    page.set_margin_bottom(24);
    page.set_margin_start(12);
    page.set_margin_end(12);
    let clamp = adw::Clamp::new();
    clamp.set_child(Some(page));
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .build()
        .upcast()
}

/// The AppImage this program is running from. A program started by some other
/// AppImage inherits its variables, so the executable must be inside `APPDIR`.
fn own_appimage(
    appimage: Option<OsString>,
    appdir: Option<OsString>,
    exe: Option<PathBuf>,
) -> Option<PathBuf> {
    let (appimage, appdir) = (PathBuf::from(appimage?), PathBuf::from(appdir?));
    let appdir = appdir.canonicalize().ok()?;
    exe?.starts_with(appdir).then_some(appimage)
}

fn home_page(offer: &adw::PreferencesGroup, sender: &ComponentSender<App>) -> gtk::Widget {
    let browse = button("Browse…", &["suggested-action", "pill"]);
    browse.set_halign(gtk::Align::Center);
    let s = sender.clone();
    browse.connect_clicked(move |_| s.input(Msg::Browse));

    let drop_here = column();
    drop_here.append(
        &gtk::Image::builder()
            .icon_name("folder-download-symbolic")
            .pixel_size(96)
            .css_classes(["dim-label"])
            .build(),
    );
    let title = label(&["title-1"]);
    title.set_label("Install AppImages");
    let hint = label(&["dim-label"]);
    hint.set_label("Drop an AppImage here");
    drop_here.append(&title);
    drop_here.append(&hint);
    drop_here.append(&browse);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.append(offer);
    page.append(&drop_here);
    scrolled(&page)
}

fn column() -> gtk::Box {
    gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .valign(gtk::Align::Center)
        .vexpand(true)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build()
}

fn label(classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .wrap(true)
        .justify(gtk::Justification::Center)
        .css_classes(classes.to_vec())
        .build()
}

fn button(text: &str, classes: &[&str]) -> gtk::Button {
    gtk::Button::builder()
        .label(text)
        .css_classes(classes.to_vec())
        .build()
}

/// Hands this launch to an already running Runroost, if there is one.
///
/// `RelmApp::run` never returns in a second instance, which would leave a
/// stuck process behind for every file opened, so relm4 is bypassed here.
fn forward_to_running() -> bool {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    let running = bus
        .call_sync(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            Some(&(APP_ID,).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            -1,
            gio::Cancellable::NONE,
        )
        .ok()
        .and_then(|reply| reply.get::<(bool,)>())
        .is_some_and(|(owned,)| owned);
    if !running {
        return false;
    }
    let app = application();
    if app.register(gio::Cancellable::NONE).is_err() || !app.is_remote() {
        return false;
    }
    // In a second instance `run` sends the command line to the first and returns.
    app.run() == glib::ExitCode::SUCCESS
}

fn application() -> adw::Application {
    adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build()
}

fn main() -> glib::ExitCode {
    if forward_to_running() {
        return glib::ExitCode::SUCCESS;
    }
    let layout = match Layout::user() {
        Ok(layout) => layout,
        Err(e) => {
            eprintln!("runroost: {e}");
            return glib::ExitCode::FAILURE;
        }
    };
    let scan = match Scan::user() {
        Ok(scan) => scan,
        Err(e) => {
            eprintln!("runroost: {e}");
            return glib::ExitCode::FAILURE;
        }
    };
    let app = application();
    app.set_accels_for_action("window.close", &["<Ctrl>w", "<Ctrl>q"]);
    // Files passed by the file manager, including to an already open window.
    app.connect_open(|app, files, _| {
        if let Some(path) = files.first().and_then(|f| f.path()) {
            BROKER.send(Msg::Open(path));
        }
        app.activate();
    });
    RelmApp::from_app(app)
        .with_broker(&BROKER)
        .run::<App>((layout, scan));
    glib::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_appimage_counts() {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let env = || (Some("/x/Some.AppImage".into()), Some(dir.clone().into()));
        let (image, appdir) = env();
        let inside = own_appimage(image, appdir, Some(dir.join("usr/bin/runroost-gtk")));
        assert_eq!(inside, Some("/x/Some.AppImage".into()));
        let (image, appdir) = env();
        let outside = own_appimage(image, appdir, Some("/usr/bin/runroost-gtk".into()));
        assert_eq!(outside, None);
    }
}
