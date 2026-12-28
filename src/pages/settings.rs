use adw::prelude::*;
use adw::{
    ActionRow, HeaderBar, NavigationPage, PreferencesGroup, PreferencesPage, SpinRow, SwitchRow,
    ToolbarView,
};
use gettextrs::gettext;
use gtk4::{Adjustment, Button};
use libshumate::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub animation_enabled: bool,
    pub animation_duration_ms: u32,
    pub start_lat: f64,
    pub start_lon: f64,
    pub start_zoom: f64,
    #[serde(default = "default_language")]
    pub language: String, // "system", "en", "ko", "ja"
}

fn default_language() -> String {
    "system".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            animation_enabled: true,
            animation_duration_ms: 400,
            start_lat: 35.8242,
            start_lon: 127.1480,
            start_zoom: 13.0,
            language: "system".to_string(),
        }
    }
}

fn settings_file_path() -> PathBuf {
    let mut path = gtk4::glib::user_config_dir();
    path.push("wayline");
    let _ = fs::create_dir_all(&path);
    path.push("settings.json");
    path
}

pub fn load_settings() -> Settings {
    let path = settings_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(s) = serde_json::from_str::<Settings>(&content) {
            return s;
        }
    }
    Settings::default()
}

pub fn save_settings(settings: &Settings) {
    let path = settings_file_path();
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, json);
    }
}


pub fn build(
    settings: Rc<RefCell<Settings>>,
    map_widget: libshumate::SimpleMap,
    on_reset_places: impl Fn() + 'static,
) -> NavigationPage {
    let page = PreferencesPage::new();

    // 1. Animation settings
    let anim_group = PreferencesGroup::builder()
        .title(&gettext("Animation"))
        .description(&gettext("Configure map transition effects when moving to a location."))
        .build();

    let anim_switch = SwitchRow::builder()
        .title(&gettext("Smooth Navigation"))
        .subtitle(&gettext("Disable to jump to locations immediately"))
        .active(settings.borrow().animation_enabled)
        .build();

    let duration_adj = Adjustment::new(
        settings.borrow().animation_duration_ms as f64,
        100.0,
        2000.0,
        50.0,
        100.0,
        0.0,
    );
    let duration_row = SpinRow::builder()
        .title(&gettext("Duration (ms)"))
        .subtitle(&gettext("Smaller values move faster"))
        .adjustment(&duration_adj)
        .sensitive(settings.borrow().animation_enabled)
        .build();

    {
        let s = settings.clone();
        let d_row = duration_row.clone();
        anim_switch.connect_active_notify(move |row| {
            let active = row.is_active();
            d_row.set_sensitive(active);
            s.borrow_mut().animation_enabled = active;
            save_settings(&s.borrow());
        });
    }

    {
        let s = settings.clone();
        duration_row.connect_value_notify(move |row| {
            s.borrow_mut().animation_duration_ms = row.value() as u32;
            save_settings(&s.borrow());
        });
    }

    anim_group.add(&anim_switch);
    anim_group.add(&duration_row);

    // 2. Startup location settings
    let start_group = PreferencesGroup::builder()
        .title(&gettext("Startup Location"))
        .description(&gettext("The initial map view shown when the app starts."))
        .build();

    let zoom_adj = Adjustment::new(settings.borrow().start_zoom, 5.0, 18.0, 1.0, 2.0, 0.0);
    let zoom_row = SpinRow::builder()
        .title(&gettext("Default Zoom Level"))
        .adjustment(&zoom_adj)
        .build();

    {
        let s = settings.clone();
        zoom_row.connect_value_notify(move |row| {
            s.borrow_mut().start_zoom = row.value();
            save_settings(&s.borrow());
        });
    }

    let set_here_row = ActionRow::builder()
        .title(&gettext("Save current map view as startup location"))
        .subtitle(&format!(
            "{}: {:.4}, {:.4}",
            gettext("Currently saved"),
            settings.borrow().start_lat,
            settings.borrow().start_lon
        ))
        .build();

    let set_here_btn = Button::builder()
        .label(&gettext("Save"))
        .valign(gtk4::Align::Center)
        .build();

    {
        let s = settings.clone();
        let map = map_widget.clone();
        let row_clone = set_here_row.clone();
        set_here_btn.connect_clicked(move |_| {
            if let Some(vp) = map.viewport() {
                let lat = vp.latitude();
                let lon = vp.longitude();
                let zoom = vp.zoom_level();
                {
                    let mut st = s.borrow_mut();
                    st.start_lat = lat;
                    st.start_lon = lon;
                    st.start_zoom = zoom;
                    save_settings(&st);
                }
                row_clone.set_subtitle(&format!(
                    "{}: {:.4}, {:.4}",
                    gettext("Saved"),
                    lat,
                    lon
                ));
            }
        });
    }

    set_here_row.add_suffix(&set_here_btn);
    start_group.add(&zoom_row);
    start_group.add(&set_here_row);

    // 3. Saved locations management
    let data_group = PreferencesGroup::builder()
        .title(&gettext("Saved Locations"))
        .build();

    let open_dir_row = ActionRow::builder()
        .title(&gettext("Open config and data folder"))
        .subtitle("~/.config/wayline")
        .build();

    let open_dir_btn = Button::builder()
        .icon_name("folder-open-symbolic")
        .css_classes(["flat", "circular"])
        .valign(gtk4::Align::Center)
        .build();

    open_dir_btn.connect_clicked(|_| {
        let mut path = gtk4::glib::user_config_dir();
        path.push("wayline");
        let _ = fs::create_dir_all(&path);
        let uri = format!("file://{}", path.display());
        let _ = gtk4::gio::AppInfo::launch_default_for_uri(&uri, gtk4::gio::AppLaunchContext::NONE);
    });

    open_dir_row.add_suffix(&open_dir_btn);

    let reset_row = ActionRow::builder()
        .title(&gettext("Reset all locations"))
        .subtitle(&gettext("Delete all saved locations"))
        .build();

    let reset_btn = Button::builder()
        .label(&gettext("Reset"))
        .css_classes(["destructive-action"])
        .valign(gtk4::Align::Center)
        .build();

    reset_btn.connect_clicked(move |_| {
        on_reset_places();
    });

    reset_row.add_suffix(&reset_btn);
    data_group.add(&open_dir_row);
    data_group.add(&reset_row);

    // 4. Language settings
    let lang_group = PreferencesGroup::builder()
        .title(&gettext("Language"))
        .description(&gettext("Changes take effect after restarting the app."))
        .build();

    let lang_model = gtk4::StringList::new(&[
        &gettext("System Default"),
        "English",
        "한국어",
        "日本語",
    ]);

    let lang_codes = ["system", "en", "ko", "ja"];
    let current_idx = lang_codes
        .iter()
        .position(|&c| c == settings.borrow().language)
        .unwrap_or(0) as u32;

    let lang_row = adw::ComboRow::builder()
        .title(&gettext("Display Language"))
        .model(&lang_model)
        .selected(current_idx)
        .build();

    {
        let s = settings.clone();
        lang_row.connect_selected_notify(move |row| {
            let idx = row.selected() as usize;
            if let Some(&code) = lang_codes.get(idx) {
                s.borrow_mut().language = code.to_string();
                save_settings(&s.borrow());
            }
        });
    }
    lang_group.add(&lang_row);

    // 5. About section
    let about_group = PreferencesGroup::builder()
        .title(&gettext("About"))
        .build();

    let about_row = ActionRow::builder()
        .title(&gettext("About Wayline"))
        .subtitle(&gettext("Version, developers, and licenses"))
        .activatable(true)
        .build();

    let next_icon = gtk4::Image::from_icon_name("go-next-symbolic");
    about_row.add_suffix(&next_icon);

    let row_clone = about_row.clone();
    about_row.connect_activated(move |_| {
        let about = adw::AboutDialog::builder()
            .application_name("Wayline")
            .application_icon("com.blshu.wayline") 
            .developer_name("Blshu")
            .version("0.1.0")
            .developers(vec!["Blshu"])
            .copyright("© 2026 Blshu")
            .license_type(gtk4::License::MitX11)
            .website("https://github.com/Blshu/wayline")
            .issue_url("https://github.com/Blshu/wayline/issues")
            .comments(&gettext("A simple GNOME-style map application built with Rust, GTK4, Libadwaita, and Libshumate."))
            .build();

        about.add_credit_section(
            Some(&gettext("Map Data & Libraries")),
            &[
                "OpenStreetMap contributors",
                "Nominatim API",
                "libshumate",
            ],
        );

        about.present(Some(&row_clone));
    });

    about_group.add(&about_row);

    page.add(&about_group);
    page.add(&lang_group);
    page.add(&anim_group);
    page.add(&start_group);
    page.add(&data_group);

    let toolbar = ToolbarView::builder().content(&page).build();
    toolbar.add_top_bar(&HeaderBar::new());

    NavigationPage::builder()
        .title(&gettext("Settings"))
        .child(&toolbar)
        .build()
}
