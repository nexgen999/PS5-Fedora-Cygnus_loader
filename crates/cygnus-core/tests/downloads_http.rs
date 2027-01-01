//! Tests d'intégration du gestionnaire de téléchargements avec un serveur
//! HTTP local (Range, débit ralenti, pannes simulées).

use cygnus_core::{
    DownloadEvent, DownloadManager, DownloadStatus, EnqueueRequest, ManagerConfig,
};
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server, StatusCode};

#[derive(Clone, Debug)]
struct LoggedRequest {
    path: String,
    method: String,
    range: Option<String>,
}

#[derive(Clone)]
struct FileState {
    data: Arc<Vec<u8>>,
    support_ranges: bool,
    slow_chunk: usize,
    slow_delay_ms: u64,
    fail_get: Arc<AtomicUsize>,
}

struct MockHttp {
    base: String,
    state: FileState,
    requests: Arc<Mutex<Vec<LoggedRequest>>>,
}

struct SlowReader {
    data: Vec<u8>,
    pos: usize,
    chunk: usize,
    delay: Duration,
}

impl Read for SlowReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let max = self.chunk.max(1);
        let n = buf.len().min(max).min(self.data.len() - self.pos);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        if !self.delay.is_zero() {
            thread::sleep(self.delay);
        }
        Ok(n)
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap()
}

impl MockHttp {
    fn start(data: Vec<u8>, support_ranges: bool, slow_chunk: usize, slow_delay_ms: u64) -> Self {
        let server = Server::http("127.0.0.1:0").expect("serveur local");
        let port = server.server_addr().to_ip().unwrap().port();
        let state = FileState {
            data: Arc::new(data),
            support_ranges,
            slow_chunk,
            slow_delay_ms,
            fail_get: Arc::new(AtomicUsize::new(0)),
        };
        let requests: Arc<Mutex<Vec<LoggedRequest>>> = Arc::new(Mutex::new(Vec::new()));
        let state_c = state.clone();
        let requests_c = requests.clone();
        thread::spawn(move || {
            for request in server.incoming_requests() {
                let state = state_c.clone();
                let requests = requests_c.clone();
                thread::spawn(move || handle_request(request, state, requests));
            }
        });
        Self {
            base: format!("http://127.0.0.1:{port}"),
            state,
            requests,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    fn requests(&self) -> Vec<LoggedRequest> {
        self.requests.lock().unwrap().clone()
    }

    fn clear_requests(&self) {
        self.requests.lock().unwrap().clear();
    }
}

fn handle_request(request: tiny_http::Request, state: FileState, log: Arc<Mutex<Vec<LoggedRequest>>>) {
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let method = request.method().clone();
    let range = request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Range"))
        .map(|h| h.value.as_str().to_string());
    log.lock().unwrap().push(LoggedRequest {
        path: path.clone(),
        method: format!("{method:?}"),
        range: range.clone(),
    });

    if path.starts_with("/absent") {
        let _ = request.respond(Response::from_string("absent").with_status_code(404));
        return;
    }

    let data = &state.data;
    let total = data.len();

    if method == Method::Head {
        // Corps vide, mais data_length = taille totale : tiny_http ajoute lui-même
        // un seul en-tête Content-Length et n'envoie pas de corps pour HEAD.
        let mut response = Response::new(
            StatusCode(200),
            Vec::new(),
            std::io::empty(),
            Some(total),
            None,
        )
        .with_header(header("Content-Type", "application/octet-stream"));
        if state.support_ranges {
            response = response.with_header(header("Accept-Ranges", "bytes"));
        }
        let _ = request.respond(response);
        return;
    }

    if method != Method::Get {
        let _ = request.respond(Response::from_string("méthode refusée").with_status_code(405));
        return;
    }

    // Panne simulée sur les GET complets (pas sur HEAD ni sur la sonde Range 0-0).
    if range.is_none()
        && state
            .fail_get
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
    {
        let _ = request.respond(Response::from_string("panne simulée").with_status_code(500));
        return;
    }

    let mut status = 200u16;
    let mut body: Vec<u8> = data.as_ref().clone();
    let mut extra_headers: Vec<Header> = Vec::new();
    if state.support_ranges {
        extra_headers.push(header("Accept-Ranges", "bytes"));
    }

    if let Some(raw_range) = range {
        if state.support_ranges {
            let parsed = raw_range
                .strip_prefix("bytes=")
                .and_then(|r| r.split_once('-'))
                .and_then(|(a, b)| {
                    let start = a.trim().parse::<usize>().ok()?;
                    let end = if b.trim().is_empty() {
                        total.saturating_sub(1)
                    } else {
                        b.trim().parse::<usize>().ok()?
                    };
                    Some((start, end))
                });
            match parsed {
                Some((start, end)) if start < total => {
                    let end = end.min(total.saturating_sub(1));
                    body = data[start..=end].to_vec();
                    status = 206;
                    extra_headers.push(header(
                        "Content-Range",
                        &format!("bytes {start}-{end}/{total}"),
                    ));
                }
                _ => {
                    let _ = request.respond(
                        Response::empty(StatusCode(416))
                            .with_header(header("Content-Range", &format!("bytes */{total}"))),
                    );
                    return;
                }
            }
        }
    }

    let reader = SlowReader {
        data: body.clone(),
        pos: 0,
        chunk: if state.slow_chunk == 0 { body.len().max(1) } else { state.slow_chunk },
        delay: Duration::from_millis(state.slow_delay_ms),
    };
    let mut response = Response::new(
        StatusCode(status),
        Vec::new(),
        reader,
        Some(body.len()),
        None,
    )
    .with_header(header("Content-Type", "application/octet-stream"));
    for h in extra_headers {
        response = response.with_header(h);
    }
    let _ = request.respond(response);
}

fn payload(size: usize) -> Vec<u8> {
    (0..size).map(|i| ((i * 31 + 7) % 251) as u8).collect()
}

fn manager(
    dest: &std::path::Path,
    state: &std::path::Path,
    segmented: bool,
    max_concurrent: usize,
    threshold: u64,
) -> (DownloadManager, Arc<Mutex<Vec<DownloadEvent>>>) {
    let events: Arc<Mutex<Vec<DownloadEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_c = events.clone();
    let config = ManagerConfig::new(dest, state)
        .with_max_concurrent(max_concurrent)
        .with_segmented(segmented)
        .with_threshold(threshold)
        .with_auto_retries(0)
        .with_tick_ms(40)
        .with_on_event(Arc::new(move |event| {
            events_c.lock().unwrap().push(event);
        }));
    let manager = DownloadManager::new(config);
    manager.start();
    (manager, events)
}

async fn wait_until<F: Fn() -> bool>(timeout_secs: u64, condition: F) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        if condition() {
            return true;
        }
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn req(url: String, name: Option<&str>, title: Option<&str>) -> EnqueueRequest {
    EnqueueRequest {
        url,
        name: name.map(str::to_string),
        title: title.map(str::to_string),
        source_id: Some("test-source".to_string()),
        dest_dir: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn telechargement_simple_nom_propre_et_historique() {
    let data = payload(180_000);
    let server = MockHttp::start(data.clone(), true, 0, 0);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("downloads");
    let state = dir.path().join("state");
    let (mgr, events) = manager(&dest, &state, false, 2, 1024);

    let item = mgr
        .enqueue(req(
            server.url("/files/PPSA%20Test.pkg?token=abc"),
            Some("Mon Jeu: Édition Test"),
            Some("Mon Jeu"),
        ))
        .unwrap();
    assert_eq!(item.status, DownloadStatus::Queued);
    assert_eq!(item.name, "Mon Jeu Édition Test.pkg");
    assert_eq!(item.host_id, "generic_http");

    assert!(wait_until(10, || mgr.get(&item.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    let done = mgr.get(&item.id).unwrap();
    assert_eq!(done.received, data.len() as u64);
    assert_eq!(done.total, Some(data.len() as u64));
    assert_eq!(done.error, None);
    assert!(done.completed_at.is_some());
    assert_eq!(done.speed_bps, 0.0);
    let path = PathBuf::from(&done.dest);
    assert_eq!(path.file_name().unwrap().to_string_lossy(), "Mon Jeu Édition Test.pkg");
    assert_eq!(fs::read(&path).unwrap(), data);
    assert!(!dest.join("Mon Jeu Édition Test.pkg.part").exists());

    let history = mgr.history();
    assert_eq!(history.len(), 1);
    let h = &history[0];
    assert_eq!(h.status, "completed");
    assert_eq!(h.title, "Mon Jeu");
    assert_eq!(h.url, server.url("/files/PPSA%20Test.pkg?token=abc"));
    assert_eq!(h.folder, dest.to_string_lossy());
    assert_eq!(h.size, data.len() as u64);
    assert_eq!(h.name, "Mon Jeu Édition Test.pkg");
    assert_eq!(h.host, "HTTP générique");
    assert!(!h.date.is_empty());

    // Événements de progression : la courbe de vitesse reçoit bien des données.
    {
        let ev = events.lock().unwrap();
        assert!(!ev.is_empty());
        assert!(ev.iter().any(|e| e.completed_count >= 1));
    }

    // Un deuxième téléchargement du même nom ne doit pas écraser le premier.
    let item2 = mgr
        .enqueue(req(server.url("/files/PPSA%20Test.pkg"), Some("Mon Jeu: Édition Test"), None))
        .unwrap();
    assert_eq!(item2.name, "Mon Jeu Édition Test (1).pkg");
    assert!(wait_until(10, || mgr.get(&item2.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    assert_eq!(fs::read(&path).unwrap(), data);
    assert_eq!(fs::read(dest.join("Mon Jeu Édition Test (1).pkg")).unwrap(), data);

    // clear_completed retire les terminés de la liste, pas l'historique.
    assert_eq!(mgr.clear_completed(), 2);
    assert!(mgr.list().is_empty());
    assert_eq!(mgr.history().len(), 2);
    mgr.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_reprise_par_range_et_annulation() {
    let data = payload(600_000);
    let server = MockHttp::start(data.clone(), true, 16_384, 15);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("downloads");
    let state = dir.path().join("state");
    let (mgr, _events) = manager(&dest, &state, false, 1, 1024);

    let item = mgr.enqueue(req(server.url("/files/lent.pkg"), Some("lent.pkg"), Some("Lent"))).unwrap();
    assert!(wait_until(5, || mgr.get(&item.id).map(|i| i.received > 60_000).unwrap_or(false)).await);
    assert!(mgr.pause(&item.id));
    assert!(wait_until(5, || mgr.get(&item.id).map(|i| i.status == DownloadStatus::Paused).unwrap_or(false)).await);
    let paused = mgr.get(&item.id).unwrap();
    let part = dest.join("lent.pkg.part");
    assert!(part.exists(), "le fichier .part doit rester après une pause");
    let part_len = fs::metadata(&part).unwrap().len();
    assert!(part_len > 0 && part_len < data.len() as u64, "taille partielle : {part_len}");
    assert_eq!(paused.received, part_len);
    assert!(!dest.join("lent.pkg").exists());

    // La reprise attend que l'ancienne tâche ait rendu la main.
    assert!(
        wait_until(5, || mgr.resume(&item.id)).await,
        "resume doit être accepté après la pause"
    );
    assert!(wait_until(10, || mgr.get(&item.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    let done = mgr.get(&item.id).unwrap();
    assert_eq!(fs::read(&done.dest).unwrap(), data);
    assert!(!part.exists());
    let get_ranges: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "Get")
        .filter_map(|r| r.range)
        .collect();
    assert!(
        get_ranges.iter().any(|r| r.starts_with("bytes=") && r.ends_with('-')),
        "une reprise HTTP Range est attendue : {get_ranges:?}"
    );

    // Annulation d'un téléchargement en cours : fichier final et .part supprimés.
    let item2 = mgr.enqueue(req(server.url("/files/lent2.pkg"), Some("lent2.pkg"), Some("À annuler"))).unwrap();
    assert!(wait_until(5, || mgr.get(&item2.id).map(|i| i.received > 30_000).unwrap_or(false)).await);
    assert!(mgr.cancel(&item2.id));
    assert!(wait_until(5, || mgr.get(&item2.id).map(|i| i.status == DownloadStatus::Cancelled).unwrap_or(false)).await);
    assert!(wait_until(5, || {
        !dest.join("lent2.pkg").exists()
            && !dest.join("lent2.pkg.part").exists()
            && !dest.join("lent2.pkg.part.0").exists()
    })
    .await);
    let cancelled = mgr.get(&item2.id).unwrap();
    assert_eq!(cancelled.received, 0);
    let history = mgr.history();
    assert!(history.iter().any(|h| h.status == "cancelled" && h.name == "lent2.pkg"));
    assert!(history.iter().any(|h| h.status == "completed" && h.name == "lent.pkg"));

    // Une nouvelle tentative après annulation repart de zéro et réussit.
    assert!(wait_until(5, || mgr.retry(&item2.id)).await);
    assert!(wait_until(10, || mgr.get(&item2.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    assert_eq!(fs::read(dest.join("lent2.pkg")).unwrap(), data);
    mgr.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn limite_de_telechargements_simultanes() {
    let data = payload(160_000);
    let server = MockHttp::start(data.clone(), false, 8192, 12);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("downloads");
    let state = dir.path().join("state");
    let (mgr, events) = manager(&dest, &state, false, 1, 1024);

    let a = mgr.enqueue(req(server.url("/files/a.pkg"), None, None)).unwrap();
    let b = mgr.enqueue(req(server.url("/files/b.pkg"), None, None)).unwrap();
    assert!(wait_until(15, || {
        [&a.id, &b.id]
            .iter()
            .all(|id| mgr.get(id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false))
    })
    .await);
    assert_eq!(fs::read(dest.join("a.pkg")).unwrap(), data);
    assert_eq!(fs::read(dest.join("b.pkg")).unwrap(), data);

    {
        let ev = events.lock().unwrap();
        let max_active = ev.iter().map(|e| e.active_count).max().unwrap_or(0);
        assert!(max_active <= 1, "jamais plus d'un téléchargement actif, vu {max_active}");
        assert!(ev.iter().any(|e| e.queued_count >= 1), "le second élément doit attendre en file");
    }
    mgr.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn telechargement_segmente_et_reprise_des_segments() {
    let data = payload(400_000);
    let server = MockHttp::start(data.clone(), true, 16_384, 4);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("downloads");
    let state = dir.path().join("state");
    let (mgr, _events) = manager(&dest, &state, true, 1, 10_000);

    let item = mgr.enqueue(req(server.url("/files/seg.pkg"), Some("seg.pkg"), Some("Segmenté"))).unwrap();
    assert!(wait_until(10, || mgr.get(&item.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    let done = mgr.get(&item.id).unwrap();
    assert_eq!(done.segment_count, Some(4));
    assert_eq!(done.received, data.len() as u64);
    assert_eq!(fs::read(&done.dest).unwrap(), data);
    for i in 0..4 {
        assert!(!dest.join(format!("seg.pkg.part.{i}")).exists());
    }
    assert!(!dest.join("seg.pkg.part").exists());
    let range_gets: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "Get")
        .filter_map(|r| r.range)
        .filter(|r| r != "bytes=0-0") // sonde initiale de taille
        .collect();
    assert_eq!(range_gets.len(), 4, "4 requêtes GET segmentées attendues : {range_gets:?}");
    assert!(range_gets.iter().all(|r| r.starts_with("bytes=") && r.contains('-') && !r.ends_with('-')));
    assert!(range_gets.iter().any(|r| r.starts_with("bytes=0-99999")));
    assert!(range_gets.iter().any(|r| r.starts_with("bytes=300000-399999")));

    // Un petit fichier ne doit pas être segmenté.
    let small = MockHttp::start(payload(2_000), true, 0, 0);
    let small_item = mgr.enqueue(req(small.url("/files/petit.pkg"), None, None)).unwrap();
    assert!(wait_until(10, || mgr.get(&small_item.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    assert_eq!(mgr.get(&small_item.id).unwrap().segment_count, None);
    assert_eq!(fs::read(dest.join("petit.pkg")).unwrap(), payload(2_000));
    mgr.shutdown();

    // Pause puis reprise d'un téléchargement segmenté : les segments déjà reçus sont gardés.
    let big = payload(500_000);
    let slow = MockHttp::start(big.clone(), true, 8192, 20);
    let dest2 = dir.path().join("downloads2");
    let state2 = dir.path().join("state2");
    let (mgr2, _events2) = manager(&dest2, &state2, true, 1, 10_000);
    let item2 = mgr2.enqueue(req(slow.url("/files/gros.pkg"), None, None)).unwrap();
    assert!(wait_until(8, || {
        mgr2.get(&item2.id)
            .map(|i| i.segment_count == Some(4) && i.received > 40_000)
            .unwrap_or(false)
    })
    .await);
    assert!(mgr2.pause(&item2.id));
    assert!(wait_until(5, || mgr2.get(&item2.id).map(|i| i.status == DownloadStatus::Paused).unwrap_or(false)).await);
    let seg_files: Vec<String> = (0..4)
        .filter(|i| dest2.join(format!("gros.pkg.part.{i}")).exists())
        .map(|i| format!("part.{i}"))
        .collect();
    assert!(!seg_files.is_empty(), "au moins un segment partiel doit rester");
    let partial_total: u64 = (0..4)
        .map(|i| fs::metadata(dest2.join(format!("gros.pkg.part.{i}"))).map(|m| m.len()).unwrap_or(0))
        .sum();
    assert!(partial_total > 0 && partial_total < big.len() as u64);
    assert!(!dest2.join("gros.pkg").exists());
    assert!(wait_until(5, || mgr2.resume(&item2.id)).await);
    assert!(wait_until(12, || mgr2.get(&item2.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    assert_eq!(fs::read(dest2.join("gros.pkg")).unwrap(), big);
    for i in 0..4 {
        assert!(!dest2.join(format!("gros.pkg.part.{i}")).exists());
    }
    mgr2.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn echec_puis_nouvelle_tentative() {
    let data = payload(120_000);
    let server = MockHttp::start(data.clone(), false, 0, 0);
    server.state.fail_get.store(1, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("downloads");
    let state = dir.path().join("state");
    let (mgr, _events) = manager(&dest, &state, false, 1, 1024);

    let item = mgr.enqueue(req(server.url("/files/echec.pkg"), Some("echec.pkg"), Some("Échec"))).unwrap();
    assert!(wait_until(10, || mgr.get(&item.id).map(|i| i.status == DownloadStatus::Failed).unwrap_or(false)).await);
    let failed = mgr.get(&item.id).unwrap();
    let message = failed.error.clone().unwrap_or_default();
    assert!(message.contains("500") || message.contains("indisponible"), "message : {message}");
    assert!(!dest.join("echec.pkg").exists());
    assert_eq!(mgr.history()[0].status, "failed");
    assert_eq!(mgr.history()[0].error.as_deref(), Some(message.as_str()));

    // Le serveur répond maintenant correctement.
    assert!(mgr.retry(&item.id));
    assert!(wait_until(10, || mgr.get(&item.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    assert_eq!(fs::read(dest.join("echec.pkg")).unwrap(), data);
    assert_eq!(mgr.history()[0].status, "completed");
    assert_eq!(mgr.history().len(), 2);

    // URL invalide : refusée proprement, aucun élément ajouté.
    assert!(mgr.enqueue(req("ftp://exemple.org/fichier".into(), None, None)).is_err());
    assert!(mgr.enqueue(req("pas une url".into(), None, None)).is_err());

    // Hôte inconnu ou absent : le plugin générique est utilisé et l'échec est clair.
    let absent = mgr.enqueue(req(server.url("/absent.pkg"), None, Some("Absent"))).unwrap();
    assert!(wait_until(10, || mgr.get(&absent.id).map(|i| i.status == DownloadStatus::Failed).unwrap_or(false)).await);
    assert!(mgr.get(&absent.id).unwrap().error.unwrap_or_default().contains("404"));
    mgr.shutdown();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reprise_apres_redemarrage_et_historique_persistant() {
    let data = payload(450_000);
    let server = MockHttp::start(data.clone(), true, 8192, 18);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("downloads");
    let state = dir.path().join("state");
    let (mgr, _events) = manager(&dest, &state, false, 1, 1024);

    let item = mgr.enqueue(req(server.url("/files/coupure.pkg"), Some("coupure.pkg"), Some("Coupure"))).unwrap();
    assert!(wait_until(5, || mgr.get(&item.id).map(|i| i.received > 40_000).unwrap_or(false)).await);
    assert!(mgr.pause(&item.id));
    assert!(wait_until(5, || mgr.get(&item.id).map(|i| i.status == DownloadStatus::Paused).unwrap_or(false)).await);
    mgr.shutdown();
    tokio::time::sleep(Duration::from_millis(150)).await;

    let queue_path = state.join("queue.json");
    let mut queue: serde_json::Value = serde_json::from_str(&fs::read_to_string(&queue_path).unwrap()).unwrap();
    let status = queue["items"][0]["status"].as_str().unwrap_or("").to_string();
    assert_eq!(status, "paused", "la file doit être sauvegardée sur disque");
    // Simule un arrêt brutal : l'élément était en cours, il repart en file au redémarrage.
    queue["items"][0]["status"] = serde_json::Value::String("running".into());
    fs::write(&queue_path, serde_json::to_vec_pretty(&queue).unwrap()).unwrap();
    let part = dest.join("coupure.pkg.part");
    assert!(part.exists());
    let part_len = fs::metadata(&part).unwrap().len();
    assert!(part_len > 0 && part_len < data.len() as u64);

    server.clear_requests();
    let (mgr2, _events2) = manager(&dest, &state, false, 1, 1024);
    assert!(wait_until(12, || mgr2.get(&item.id).map(|i| i.status == DownloadStatus::Completed).unwrap_or(false)).await);
    let done = mgr2.get(&item.id).unwrap();
    assert_eq!(done.received, data.len() as u64);
    assert_eq!(fs::read(done.dest).unwrap(), data);
    let get_ranges: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| r.method == "Get")
        .filter_map(|r| r.range)
        .collect();
    assert!(
        get_ranges.iter().any(|r| r.starts_with("bytes=") && r.ends_with('-')),
        "la reprise après redémarrage doit utiliser Range : {get_ranges:?}"
    );
    mgr2.shutdown();

    // Un troisième démarrage retrouve l'historique.
    let (mgr3, _events3) = manager(&dest, &state, false, 1, 1024);
    let history = mgr3.history();
    assert!(history.iter().any(|h| h.status == "completed" && h.title == "Coupure"));
    mgr3.shutdown();
}
