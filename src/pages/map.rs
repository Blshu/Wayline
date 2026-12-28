use gettextrs::gettext;
use gtk4::prelude::*;
use libshumate::prelude::*;
use libshumate::{MapSourceRegistry, Marker, MarkerLayer, SimpleMap};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Deserialize, Debug)]
struct NominatimResult {
    lat: String,
    lon: String,
    display_name: String,
}

fn places_file_path() -> PathBuf {
    let mut path = gtk4::glib::user_config_dir();
    path.push("wayline");
    let _ = fs::create_dir_all(&path);
    path.push("places.json");
    path
}

pub fn load_places() -> Vec<Place> {
    let path = places_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(places) = serde_json::from_str::<Vec<Place>>(&content) {
            return places;
        }
    }
    vec![
        Place {
            name: gettext("Home"),
            lat: 35.8242,
            lon: 127.1480,
        },
        Place {
            name: gettext("Jeonju Hanok Village"),
            lat: 35.8147,
            lon: 127.1526,
        },
    ]
}

pub fn save_places(places: &[Place]) {
    let path = places_file_path();
    if let Ok(json) = serde_json::to_string_pretty(places) {
        let _ = fs::write(path, json);
    }
}

pub fn add_marker(layer: &MarkerLayer, place: &Place) -> Marker {
    let marker = Marker::new();
    marker.set_location(place.lat, place.lon);

    let pin = gtk4::Image::from_icon_name("mark-location-symbolic");
    pin.set_pixel_size(18);
    pin.set_tooltip_text(Some(&place.name));
    pin.add_css_class("map-pin");
    marker.set_child(Some(&pin));

    layer.add_marker(&marker);
    marker
}

pub fn search_location(query: &str) -> Option<(f64, f64, String)> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("Wayline/0.1 (com.blshu.wayline)")
        .build()
        .ok()?;

    let results: Vec<NominatimResult> = client
        .get("https://nominatim.openstreetmap.org/search")
        .query(&[("q", query), ("format", "json"), ("limit", "1")])
        .send()
        .ok()?
        .json()
        .ok()?;

    let first = results.into_iter().next()?;
    let lat = first.lat.parse::<f64>().ok()?;
    let lon = first.lon.parse::<f64>().ok()?;
    Some((lat, lon, first.display_name))
}

pub fn build(places: &[Place]) -> (adw::NavigationPage, SimpleMap, MarkerLayer, Vec<Marker>) {
    let map = SimpleMap::new();

    let provider = gtk4::CssProvider::new();
    provider.load_from_string(
        "
        .map-pin {
            color: white;
            background-color: #ed333b;
            border-radius: 9999px;
            padding: 6px;
            border: 2px solid white;
            box-shadow: 0 2px 6px rgba(0, 0, 0, 0.35);
        }
        ",
    );
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let registry = MapSourceRegistry::with_defaults();
    if let Some(source) = registry.by_id(libshumate::MAP_SOURCE_OSM_MAPNIK) {
        map.set_map_source(Some(&source));
    }

    let viewport = map.viewport().unwrap();
    viewport.set_location(35.8242, 127.1480);
    viewport.set_zoom_level(13.0);

    let marker_layer = MarkerLayer::new(&viewport);
    map.add_overlay_layer(&marker_layer);

    let mut markers = Vec::new();
    for place in places {
        markers.push(add_marker(&marker_layer, place));
    }

    let header_bar = adw::HeaderBar::new();

    let search_entry = gtk4::SearchEntry::builder()
        .placeholder_text(&gettext("Search location (e.g. Jeonju Station)"))
        .hexpand(true)
        .build();

    header_bar.set_title_widget(Some(&search_entry));

    let map_clone = map.clone();
    search_entry.connect_activate(move |entry| {
        let query = entry.text().trim().to_string();
        if query.is_empty() {
            return;
        }

        entry.set_sensitive(false);

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = search_location(&query);
            let _ = tx.send(res);
        });

        let map_inner = map_clone.clone();
        let entry_inner = entry.clone();

        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
            match rx.try_recv() {
                Ok(Some((lat, lon, _name))) => {
                    if let Some(m) = map_inner.map() {
                        m.go_to_full_with_duration(lat, lon, 16.0, 400);
                    }
                    entry_inner.set_sensitive(true);
                    gtk4::glib::ControlFlow::Break
                }
                Ok(None) => {
                    entry_inner.set_sensitive(true);
                    gtk4::glib::ControlFlow::Break
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    gtk4::glib::ControlFlow::Continue
                }
                Err(_) => {
                    entry_inner.set_sensitive(true);
                    gtk4::glib::ControlFlow::Break
                }
            }
        });
    });

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header_bar);
    toolbar_view.set_content(Some(&map));

    let page = adw::NavigationPage::builder()
        .title(&gettext("Map"))
        .child(&toolbar_view)
        .build();

    (page, map, marker_layer, markers)
}
