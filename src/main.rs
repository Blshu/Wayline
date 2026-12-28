mod pages;

use adw::prelude::*;
use adw::{
    Application, ApplicationWindow, HeaderBar, NavigationPage, NavigationSplitView, ToolbarView,
};
use gettextrs::{
    bind_textdomain_codeset, bindtextdomain, gettext, setlocale, textdomain, LocaleCategory,
};
use gtk4::{
    Align, Box as GtkBox, Button, Entry, GestureClick, Label, ListBox, ListBoxRow, Orientation,
    SelectionMode, Separator,
};
use libshumate::prelude::*;
use libshumate::Marker;
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "com.blshu.wayline";

fn init_i18n() {
    let settings = pages::settings::load_settings();
    if settings.language != "system" {
        unsafe {
            std::env::set_var("LANGUAGE", &settings.language);
        }
    }

    unsafe {
        setlocale(LocaleCategory::LcAll, "");
    }
    let locale_dir = if std::env::var("FLATPAK_ID").is_ok() {
        "/app/share/locale"
    } else {
        "./locale"
    };
    let _ = bindtextdomain("wayline", locale_dir);
    let _ = bind_textdomain_codeset("wayline", "UTF-8");
    let _ = textdomain("wayline");
}


fn main() -> gtk4::glib::ExitCode {
    init_i18n();
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

fn add_place_row(
    name: &str,
    places_list: &ListBox,
    places: &Rc<RefCell<Vec<pages::map::Place>>>,
    marker_layer: &libshumate::MarkerLayer,
) {
    let row_box = GtkBox::builder()
        .orientation(Orientation::Horizontal)
        .spacing(6)
        .margin_top(4)
        .margin_bottom(4)
        .margin_start(12)
        .margin_end(4)
        .build();

    let label = Label::builder()
        .label(name)
        .halign(Align::Start)
        .hexpand(true)
        .build();

    let delete_btn = Button::builder()
        .icon_name("user-trash-symbolic")
        .css_classes(["flat", "circular"])
        .tooltip_text(&gettext("Delete location"))
        .valign(Align::Center)
        .build();

    row_box.append(&label);
    row_box.append(&delete_btn);

    let row = gtk4::ListBoxRow::builder().child(&row_box).build();
    places_list.append(&row);

    let list_clone = places_list.clone();
    let places_clone = places.clone();
    let layer_clone = marker_layer.clone();
    let row_clone = row.clone();

    delete_btn.connect_clicked(move |_| {
        let idx = row_clone.index() as usize;

        {
            let mut p_vec = places_clone.borrow_mut();
            if idx < p_vec.len() {
                p_vec.remove(idx);
                pages::map::save_places(&p_vec);
            }
        }

        layer_clone.remove_all();
        for place in places_clone.borrow().iter() {
            pages::map::add_marker(&layer_clone, place);
        }

        list_clone.remove(&row_clone);
    });
}

fn build_ui(app: &Application) {
    let menu_list = ListBox::builder()
        .selection_mode(SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .build();

    let items = [gettext("Map"), gettext("Settings")];
    for item in items {
        let label = Label::builder()
            .label(item)
            .halign(Align::Start)
            .margin_top(8)
            .margin_bottom(8)
            .margin_start(12)
            .build();
        menu_list.append(&label);
    }

    let separator = Separator::builder()
        .orientation(Orientation::Horizontal)
        .margin_start(12)
        .margin_end(12)
        .build();

    let places = Rc::new(RefCell::new(pages::map::load_places()));

    let places_list = ListBox::builder()
        .selection_mode(SelectionMode::Single)
        .css_classes(["navigation-sidebar"])
        .build();

    let sidebar_box = GtkBox::builder()
        .orientation(Orientation::Vertical)
        .spacing(4)
        .build();
    sidebar_box.append(&menu_list);
    sidebar_box.append(&separator);
    sidebar_box.append(&places_list);

    let sidebar_toolbar = ToolbarView::builder().content(&sidebar_box).build();
    sidebar_toolbar.add_top_bar(&HeaderBar::new());

    let sidebar_page = NavigationPage::builder()
        .title("Wayline")
        .child(&sidebar_toolbar)
        .build();

    let (map_page, map_widget, marker_layer, initial_markers) =
        pages::map::build(&places.borrow());

    let markers = Rc::new(RefCell::new(initial_markers));
    let settings = Rc::new(RefCell::new(pages::settings::load_settings()));
    let settings_page = {
        let places_clone = places.clone();
        let list_clone = places_list.clone();
        let layer_clone = marker_layer.clone();
        let markers_clone = markers.clone();

        pages::settings::build(settings.clone(), map_widget.clone(), move || {
            places_clone.borrow_mut().clear();
            pages::map::save_places(&[]);
            layer_clone.remove_all();
            markers_clone.borrow_mut().clear();
            while let Some(row) = list_clone.row_at_index(0) {
                list_clone.remove(&row);
            }
        })
    };

    for place in places.borrow().iter() {
        add_place_row(&place.name, &places_list, &places, &marker_layer);
    }

    let split_view = NavigationSplitView::builder()
        .sidebar(&sidebar_page)
        .content(&map_page)
        .build();

    {
        let split_view_clone = split_view.clone();
        let map_page_clone = map_page.clone();
        let settings_page_clone = settings_page.clone();
        let places_list_clone = places_list.clone();

        menu_list.connect_row_selected(move |_, row: Option<&ListBoxRow>| {
            if let Some(row) = row {
                places_list_clone.unselect_all();
                match row.index() {
                    0 => split_view_clone.set_content(Some(&map_page_clone)),
                    1 => split_view_clone.set_content(Some(&settings_page_clone)),
                    _ => {}
                }
            }
        });
    }

    if let Some(vp) = map_widget.viewport() {
        let st = settings.borrow();
        vp.set_location(st.start_lat, st.start_lon);
        vp.set_zoom_level(st.start_zoom);
    }

    {
        let places_clone = places.clone();
        let split_view_clone = split_view.clone();
        let map_page_clone = map_page.clone();
        let menu_list_clone = menu_list.clone();
        let map_widget_clone = map_widget.clone();
        let settings_clone = settings.clone();

        places_list.connect_row_selected(move |_, row: Option<&ListBoxRow>| {
            if let Some(row) = row {
                menu_list_clone.unselect_all();
                let idx = row.index() as usize;
                if let Some(place) = places_clone.borrow().get(idx) {
                    split_view_clone.set_content(Some(&map_page_clone));
                    if let Some(m) = map_widget_clone.map() {
                        let st = settings_clone.borrow();
                        let duration = if st.animation_enabled {
                            st.animation_duration_ms
                        } else {
                            0
                        };
                        m.go_to_full_with_duration(place.lat, place.lon, 16.0, duration);
                    }
                }
            }
        });
    }

    let window = ApplicationWindow::builder()
        .application(app)
        .default_width(800)
        .default_height(500)
        .content(&split_view)
        .build();

    let click = GestureClick::new();
    click.set_button(3);

    let map_clone = map_widget.clone();
    let window_clone = window.clone();
    let places_clone = places.clone();
    let places_list_clone = places_list.clone();
    let marker_layer_clone = marker_layer.clone();
    let markers_clone = markers.clone();

    click.connect_pressed(move |_, _, x, y| {
        let Some(vp) = map_clone.viewport() else {
            return;
        };
        let (lat, lon) = vp.widget_coords_to_location(&map_clone, x, y);

        let entry = Entry::builder()
            .placeholder_text(&gettext("Location name (e.g. School, Store)"))
            .build();

        let dialog = adw::AlertDialog::builder()
            .heading(&gettext("Add New Location"))
            .body(format!("{}: {:.5}, {:.5}", gettext("Coordinates"), lat, lon))
            .extra_child(&entry)
            .default_response("add")
            .close_response("cancel")
            .build();

        dialog.add_response("cancel", &gettext("Cancel"));
        dialog.add_response("add", &gettext("Add"));
        dialog.set_response_appearance("add", adw::ResponseAppearance::Suggested);

        let places_inner = places_clone.clone();
        let list_inner = places_list_clone.clone();
        let layer_inner = marker_layer_clone.clone();
        let markers_inner = markers_clone.clone();

        dialog.connect_response(None, move |_, response| {
            if response == "add" {
                let name = entry.text().trim().to_string();
                if name.is_empty() {
                    return;
                }
                let new_place = pages::map::Place {
                    name: name.clone(),
                    lat,
                    lon,
                };

                let new_marker = pages::map::add_marker(&layer_inner, &new_place);
                markers_inner.borrow_mut().push(new_marker);
                add_place_row(&name, &list_inner, &places_inner, &layer_inner);

                places_inner.borrow_mut().push(new_place);
                pages::map::save_places(&places_inner.borrow());
            }
        });

        dialog.present(Some(&window_clone));
    });

    map_widget.add_controller(click);
    window.present();
}
