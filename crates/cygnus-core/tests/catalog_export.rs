//! Tests d'intégration du catalogue avec un faux export servi en local.

use cygnus_core::cache::ImageCache;
use cygnus_core::catalog::{CatalogQuery, LoadMode};
use cygnus_core::CatalogService;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tiny_http::{Header, Response, Server, StatusCode};

struct MockExport {
    base: String,
    routes: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    requests: Arc<Mutex<Vec<String>>>,
    fail_index: Arc<AtomicBool>,
}

impl MockExport {
    fn start() -> Self {
        let server = Server::http("127.0.0.1:0").expect("serveur local");
        let port = server.server_addr().to_ip().unwrap().port();
        let routes: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::new(Mutex::new(HashMap::new()));
        let requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let fail_index = Arc::new(AtomicBool::new(false));
        let routes_c = routes.clone();
        let requests_c = requests.clone();
        let fail_c = fail_index.clone();
        thread::spawn(move || {
            for request in server.incoming_requests() {
                let path = request.url().split('?').next().unwrap_or("").to_string();
                requests_c.lock().unwrap().push(path.clone());
                if fail_c.load(Ordering::SeqCst) && path.ends_with("index.json") {
                    let _ = request.respond(Response::from_string("panne").with_status_code(503));
                    continue;
                }
                let body = routes_c.lock().unwrap().get(&path).cloned();
                match body {
                    Some(bytes) => {
                        let response = Response::from_data(bytes).with_header(
                            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap(),
                        );
                        let _ = request.respond(response);
                    }
                    None => {
                        let _ = request.respond(Response::from_string("introuvable").with_status_code(404));
                    }
                }
            }
        });
        Self {
            base: format!("http://127.0.0.1:{port}/export/"),
            routes,
            requests,
            fail_index,
        }
    }

    fn put(&self, path: &str, bytes: Vec<u8>) {
        self.routes.lock().unwrap().insert(path.to_string(), bytes);
    }

    fn clear_requests(&self) {
        self.requests.lock().unwrap().clear();
    }

    fn requested(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn entry(id: &str, title: &str, title_id: &str, category: &str, source: &str, nps: Option<&str>) -> Value {
    let mut value = json!({
        "id": id,
        "titleId": title_id,
        "title": title,
        "normalizedTitle": title,
        "category": category,
        "catalogSource": source,
        "catalogSourceName": format!("Source {source}"),
        "version": "v1.00",
        "size": "1 MB",
        "sizeBytes": 1_000_000,
        "genres": ["Action"],
        "icon": "https://example.org/cover.png",
        "description": format!("Description de {title}"),
        "links": [{"name": "Miroir", "url": "https://archive.org/download/x/y.pkg", "type": "Base Game"}],
        "hasUpdates": false,
        "releaseDate": "2024-01-01"
    });
    if let Some(t) = nps {
        value["npsType"] = json!(t);
    }
    value
}

fn file(path: &str, kind: &str, group: Option<&str>, platform: &str, ty: &str, bytes: &[u8], count: usize, compressed: bool, format: Option<&str>) -> Value {
    let mut f = json!({
        "path": path,
        "kind": kind,
        "platform": platform,
        "type": ty,
        "label": format!("{platform} · {ty}"),
        "count": count,
        "bytes": bytes.len(),
    });
    if let Some(g) = group {
        f["group"] = json!(g);
    }
    if compressed {
        f["compressed"] = json!(true);
    }
    if let Some(fmt) = format {
        f["format"] = json!(fmt);
    }
    f
}

fn build_export(generated_at: &str, base_ps5: &[Value], base_ps4: &[Value], base_hb: &[Value], nps_psp: &[Value]) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let ps5 = serde_json::to_vec(&base_ps5).unwrap();
    let ps4 = serde_json::to_vec(&base_ps4).unwrap();
    let hb = serde_json::to_vec(&base_hb).unwrap();
    let psp = serde_json::to_vec(&nps_psp).unwrap();

    let mut all = Vec::new();
    all.extend_from_slice(base_ps5);
    all.extend_from_slice(base_ps4);
    all.extend_from_slice(base_hb);
    all.extend_from_slice(nps_psp);
    let full_json = serde_json::to_vec(&json!({"schemaVersion": 1, "generatedAt": generated_at, "entries": all})).unwrap();
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&full_json).unwrap();
    let full_gz = encoder.finish().unwrap();

    let mut files = vec![
        file("export/catalog_full.json", "full", None, "", "", &full_json, all.len(), false, Some("json")),
        file("export/catalog_full.json.gz", "full", None, "", "", &full_gz, all.len(), true, Some("json.gz")),
        file("export/catalogs/base-ps5.json", "catalog", Some("base"), "PS5", "all", &ps5, base_ps5.len(), false, None),
        file("export/catalogs/base-ps4.json", "catalog", Some("base"), "PS4", "all", &ps4, base_ps4.len(), false, None),
    ];
    if !base_hb.is_empty() {
        files.push(file("export/catalogs/base-homebrew.json", "catalog", Some("base"), "Homebrew", "all", &hb, base_hb.len(), false, None));
    }
    files.push(file("export/catalogs/nps-psp-games.json", "catalog", Some("nopaystation"), "PSP", "games", &psp, nps_psp.len(), false, None));

    let index = json!({
        "schemaVersion": 1,
        "generatedAt": generated_at,
        "description": "Test",
        "totals": {"entries": all.len(), "mainEntries": base_ps5.len() + base_ps4.len() + base_hb.len(), "npsEntries": nps_psp.len(), "files": files.len()},
        "categories": ["Homebrew", "PS4", "PS5", "PSP"],
        "npsTypes": ["Jeu"],
        "counts": {
            "byCategory": {"PS5": base_ps5.len(), "PS4": base_ps4.len(), "Homebrew": base_hb.len(), "PSP": nps_psp.len()},
            "byCatalogSource": {"blackbox": base_ps5.len(), "pippo": base_ps4.len(), "evox": base_hb.len(), "nps-psp-games": nps_psp.len()},
            "byNpsType": {"Jeu": nps_psp.len()}
        },
        "files": files,
        "champInconnu": {"nouveau": true}
    });
    (serde_json::to_vec(&index).unwrap(), ps5, ps4, hb, psp, full_gz)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chargement_leger_incremental_complet_et_hors_ligne() {
    let mock = MockExport::start();

    // ---- Export T1 : PS5 (2), PS4 (1), NPS PSP (2). Pas de Homebrew.
    let ps5 = vec![
        entry("ps5-sifu", "Sifu", "PPSA05132", "PS5", "blackbox", None),
        entry("ps5-astro", "Astro's Playroom", "PPSA01325", "PS5", "blackbox", None),
    ];
    let ps4_t1 = vec![entry("ps4-1", "Jeu PS4", "CUSA00001", "PS4", "pippo", None)];
    let hb_empty: Vec<Value> = Vec::new();
    let psp = vec![
        entry("psp-1", "Jeu PSP", "UCUS00001", "PSP", "nps-psp-games", Some("Jeu")),
        entry("psp-2", "Jeu PSP 2", "UCUS00002", "PSP", "nps-psp-games", Some("Jeu")),
    ];
    let (index, ps5_b, ps4_b, _hb_b, psp_b, full_gz) = build_export("2027-01-01T00:00:00.000Z", &ps5, &ps4_t1, &hb_empty, &psp);
    mock.put("/export/index.json", index);
    mock.put("/export/catalog_full.json.gz", full_gz);
    mock.put("/export/catalogs/base-ps5.json", ps5_b);
    mock.put("/export/catalogs/base-ps4.json", ps4_b.clone());
    mock.put("/export/catalogs/nps-psp-games.json", psp_b);
    // Un fichier complet non compressé existe aussi, mais le .gz doit être préféré.
    mock.put("/export/catalog_full.json", b"ne doit pas etre telecharge".to_vec());

    let cache = tempfile::tempdir().unwrap();
    let service = CatalogService::new(&mock.base, cache.path());
    assert!(!service.status().loaded);

    // 1. Chargement léger : base uniquement, jamais NoPayStation.
    let res = service.load(LoadMode::Light).await.unwrap();
    assert!(!res.offline);
    assert_eq!(res.status.mode, "light");
    assert_eq!(res.status.entry_count, 3);
    assert_eq!(res.downloaded_files.len(), 2);
    assert_eq!(res.status.total_entries, Some(5));
    assert_eq!(res.status.generated_at.as_deref(), Some("2027-01-01T00:00:00.000Z"));
    let reqs = mock.requested();
    assert!(!reqs.iter().any(|p| p.contains("nps-psp-games")), "le léger ne doit pas charger NoPayStation");
    assert!(!reqs.iter().any(|p| p.contains("catalog_full")));

    // Recherche et regroupement sur les entrées chargées.
    let q = service.query(&CatalogQuery { search: "sifu".into(), ..Default::default() }, &[]);
    assert_eq!(q.total, 1);
    assert_eq!(q.items[0].id, "ps5-sifu");
    assert!(service.query(&CatalogQuery { category: Some("PSP".into()), ..Default::default() }, &[]).total == 0);
    assert!(service.query(&CatalogQuery { nps_type: Some("Jeu".into()), ..Default::default() }, &[]).total == 0);
    assert_eq!(service.group("PPSA05132").len(), 1);
    assert_eq!(service.group("N/A").len(), 0);
    let featured = service.featured(4);
    assert!(!featured.is_empty());

    // 2. Deuxième chargement sans changement : tout vient du cache, seul index.json est lu.
    mock.clear_requests();
    let res2 = service.load(LoadMode::Light).await.unwrap();
    assert!(res2.downloaded_files.is_empty());
    assert_eq!(res2.reused_files.len(), 2);
    assert_eq!(mock.requested(), vec!["/export/index.json".to_string()]);

    // 3. Mise à jour incrémentale : PS4 change, Homebrew apparaît, PS5 inchangé.
    let ps4_t2 = vec![entry("ps4-1", "Jeu PS4 v2", "CUSA00001", "PS4", "pippo", None)];
    let hb = vec![entry("hb-1", "Homebrew Test", "HB0001", "Homebrew", "evox", None)];
    let (index2, ps5_b2, ps4_b2, hb_b2, psp_b2, full_gz2) = build_export("2027-01-02T00:00:00.000Z", &ps5, &ps4_t2, &hb, &psp);
    mock.put("/export/index.json", index2.clone());
    mock.put("/export/catalog_full.json.gz", full_gz2.clone());
    mock.put("/export/catalogs/base-ps5.json", ps5_b2);
    mock.put("/export/catalogs/base-ps4.json", ps4_b2);
    mock.put("/export/catalogs/base-homebrew.json", hb_b2);
    mock.put("/export/catalogs/nps-psp-games.json", psp_b2);

    mock.clear_requests();
    let info = service.check_update().await.unwrap();
    assert!(info.available);
    assert!(info.index_changed);
    assert_eq!(info.current_generated_at.as_deref(), Some("2027-01-01T00:00:00.000Z"));
    assert_eq!(info.remote_generated_at.as_deref(), Some("2027-01-02T00:00:00.000Z"));
    assert!(info.changed_files.iter().any(|c| c.path.ends_with("base-ps4.json") && c.change == "changed"));
    assert!(info.changed_files.iter().any(|c| c.path.ends_with("base-homebrew.json") && c.change == "new"));
    assert!(!info.changed_files.iter().any(|c| c.path.ends_with("base-ps5.json")));
    assert!(info.new_files.iter().any(|p| p.ends_with("base-homebrew.json")));
    assert_eq!(mock.requested(), vec!["/export/index.json".to_string()]);
    assert!(service.status().update_available);

    mock.clear_requests();
    let updated = service.update().await.unwrap();
    assert!(updated.downloaded_files.iter().any(|p| p.ends_with("base-ps4.json")));
    assert!(updated.downloaded_files.iter().any(|p| p.ends_with("base-homebrew.json")));
    assert!(updated.reused_files.iter().any(|p| p.ends_with("base-ps5.json")));
    assert_eq!(updated.status.entry_count, 4);
    assert_eq!(updated.status.generated_at.as_deref(), Some("2027-01-02T00:00:00.000Z"));
    assert!(!service.status().update_available);
    let search = service.query(&CatalogQuery { search: "v2".into(), ..Default::default() }, &[String::from("ps4-1")]);
    assert_eq!(search.total, 1);
    assert_eq!(search.items[0].title, "Jeu PS4 v2");

    // Export inchangé : plus de mise à jour.
    let info_same = service.check_update().await.unwrap();
    assert!(!info_same.available);

    // 4. Catalogue complet à la demande : un seul fichier .gz, 6 entrées.
    mock.clear_requests();
    let full = service.load(LoadMode::Full).await.unwrap();
    assert_eq!(full.status.mode, "full");
    assert_eq!(full.status.entry_count, 6);
    assert_eq!(full.downloaded_files, vec!["export/catalog_full.json.gz".to_string()]);
    let reqs = mock.requested();
    assert!(reqs.iter().any(|p| p.ends_with("catalog_full.json.gz")));
    assert!(!reqs.iter().any(|p| p.ends_with("catalog_full.json")));
    assert_eq!(service.query(&CatalogQuery { category: Some("PSP".into()), ..Default::default() }, &[]).total, 2);
    assert_eq!(service.query(&CatalogQuery::default(), &[]).facets.total_loaded, 6);

    // 5. Panne réseau : le catalogue en cache reste disponible.
    mock.fail_index.store(true, Ordering::SeqCst);
    let offline = service.load(LoadMode::Light).await.unwrap();
    assert!(offline.offline);
    assert_eq!(offline.status.entry_count, 6);
    assert_eq!(service.query(&CatalogQuery { search: "psp".into(), ..Default::default() }, &[]).total, 2);
    mock.fail_index.store(false, Ordering::SeqCst);

    // 6. Retour au léger : les anciens morceaux sont réutilisés sans téléchargement.
    let light_again = service.load(LoadMode::Light).await.unwrap();
    assert_eq!(light_again.status.mode, "light");
    assert_eq!(light_again.status.entry_count, 4);
    assert!(light_again.downloaded_files.is_empty(), "fichiers retéléchargés : {:?}", light_again.downloaded_files);
    assert_eq!(light_again.reused_files.len(), 3);

    // 7. Redémarrage hors ligne : le catalogue se restaure depuis le disque.
    drop(service);
    mock.fail_index.store(true, Ordering::SeqCst);
    let restored = CatalogService::new(&mock.base, cache.path());
    let status = restored.status();
    assert!(status.loaded);
    assert_eq!(status.mode, "light");
    assert_eq!(status.entry_count, 4);
    assert_eq!(status.generated_at.as_deref(), Some("2027-01-02T00:00:00.000Z"));
    assert_eq!(restored.query(&CatalogQuery { search: "homebrew".into(), ..Default::default() }, &[]).total, 1);
    // Une seconde exécution hors ligne ne casse rien.
    let offline2 = restored.load(LoadMode::Light).await.unwrap();
    assert!(offline2.offline);
    assert_eq!(offline2.status.entry_count, 4);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn premier_demarrage_sans_reseau_renvoie_une_erreur_claire() {
    let cache = tempfile::tempdir().unwrap();
    let service = CatalogService::new("http://127.0.0.1:1/export/", cache.path());
    let err = service.load(LoadMode::Light).await.unwrap_err();
    assert!(err.contains("export") || err.contains("joindre") || err.contains("index"), "message : {err}");
    assert!(!service.status().loaded);
}

// ---------------------------------------------------------------- cache images

struct MockImages {
    base: String,
    png: Vec<u8>,
    requests: Arc<AtomicUsize>,
}

impl MockImages {
    fn start() -> Self {
        let server = Server::http("127.0.0.1:0").expect("serveur local");
        let port = server.server_addr().to_ip().unwrap().port();
        let requests = Arc::new(AtomicUsize::new(0));
        let requests_c = requests.clone();
        let png = b"\x89PNG\r\n\x1a\nimage-de-test".to_vec();
        let png_c = png.clone();
        thread::spawn(move || {
            for request in server.incoming_requests() {
                requests_c.fetch_add(1, Ordering::SeqCst);
                let response = if request.url().ends_with("cover.png") {
                    Response::from_data(png_c.clone()).with_header(
                        Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]).unwrap(),
                    )
                } else if request.url().ends_with("page.html") {
                    Response::from_string("<html>pas une image</html>")
                } else {
                    Response::from_string("absent").with_status_code(StatusCode(404))
                };
                let _ = request.respond(response);
            }
        });
        Self {
            base: format!("http://127.0.0.1:{port}/"),
            png,
            requests,
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cache_images_disque_et_repli() {
    let server = MockImages::start();
    let dir = tempfile::tempdir().unwrap();
    let cache = ImageCache::new(dir.path().join("images"));
    let url = format!("{}cover.png", server.base);

    let first = cache.get(&url).await.unwrap();
    assert!(!first.cached);
    assert_eq!(first.mime, "image/png");
    assert_eq!(first.bytes, server.png);
    assert!(ImageCache::to_data_url(&first).starts_with("data:image/png;base64,"));

    // Deuxième lecture : disque, aucune requête réseau.
    let before = server.requests.load(Ordering::SeqCst);
    let second = cache.get(&url).await.unwrap();
    assert!(second.cached);
    assert_eq!(server.requests.load(Ordering::SeqCst), before);
    let stats = cache.stats();
    assert_eq!(stats.files, 1);
    assert_eq!(stats.bytes, server.png.len() as u64);

    // Contenu qui n'est pas une image : erreur propre, rien n'est mis en cache.
    let err = cache.get(&format!("{}page.html", server.base)).await.unwrap_err();
    assert!(err.contains("image"));
    // Fichier absent : erreur propre.
    let err404 = cache.get(&format!("{}absente.png", server.base)).await.unwrap_err();
    assert!(err404.contains("404"));
    // URL invalide et jaquette Unsplash par défaut : pas de téléchargement.
    assert!(cache.get("pas-une-url").await.is_err());
    assert!(cache.get("https://images.unsplash.com/photo-1550745165-9bc0b252726f?q=80&w=400").await.is_err());
    assert_eq!(cache.stats().files, 1);

    // Nettoyage.
    let cleared = cache.clear().unwrap();
    assert_eq!(cleared.files, 0);
    assert_eq!(cleared.bytes, 0);

    // Laisser le temps au serveur local de traiter les requêtes précédentes.
    tokio::time::sleep(Duration::from_millis(10)).await;
}
