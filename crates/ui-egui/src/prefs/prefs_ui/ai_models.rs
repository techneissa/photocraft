//! Optional local models. Workers belong to the app runtime, never the preferences draft.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Text;
use craft::ui::layout_components::Row;
use craft::ui::patterns::preferences::SettingsDraft;
use craft::ui::style::TypeRole;
use photocraft_ml::{MlError, Model, Source};

#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Idle,
    Downloading { done: u64, total: u64 },
    Installed,
}

#[derive(Clone, Debug, PartialEq)]
struct State {
    phase: Phase,
    error: Option<String>,
    /// A download ended or a model was removed: the page looks at the folders again (see [`ModelJob::update`]).
    stale: bool,
}

/// A SHA-256 check's answer, with the look it belongs to.
type Verified = (u64, Option<Source>);

struct ModelJob {
    model: Model,
    state: Arc<Mutex<State>>,
    cancel: Arc<AtomicBool>,
    confirm_remove: bool,
    /// Which models folder holds the installed model: the answer of the last look at the folders, not asked every frame.
    source: Option<Source>,
    /// The folders have been looked at since the page opened.
    checked: bool,
    /// Counts the looks, so the answer of an older SHA-256 check is dropped.
    epoch: u64,
    /// The answer of the SHA-256 check running off the UI thread, with the look it belongs to.
    verified: Arc<Mutex<Option<Verified>>>,
}

impl ModelJob {
    fn new(model: Model) -> Self {
        Self {
            model,
            state: Arc::new(Mutex::new(State { phase: Phase::Idle, error: None, stale: false })),
            cancel: Arc::new(AtomicBool::new(false)),
            confirm_remove: false,
            source: None,
            checked: false,
            epoch: 0,
            verified: Arc::new(Mutex::new(None)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn active(&self) -> bool {
        matches!(self.lock().phase, Phase::Downloading { .. })
    }

    /// Looks at the folders when the page has not yet, or a download or Remove has ended since: `found` answers from
    /// the file sizes at once; `verify` (the SHA-256 check of every file, hundreds of MB each) then runs on its own
    /// thread and replaces that answer when it arrives. Between looks the page answers from `source`, so a frame
    /// touches no file. Only local presence is probed: opening Preferences never starts a network request.
    fn update(&mut self, ctx: &egui::Context, found: impl Fn(Model) -> Option<Source>, verify: Option<Verify>) {
        if let Some((epoch, source)) = self.verified.lock().unwrap_or_else(PoisonError::into_inner).take()
            && epoch == self.epoch
        {
            self.source = source;
        }
        if !self.active() && (!self.checked || std::mem::take(&mut self.lock().stale)) {
            self.checked = true;
            self.epoch += 1;
            self.source = found(self.model);
            if let (Some(verify), Some(_)) = (verify, self.source) {
                let (model, epoch, inbox, ctx) = (self.model, self.epoch, Arc::clone(&self.verified), ctx.clone());
                // A thread that cannot start leaves the answer from the sizes.
                let _ = std::thread::Builder::new().name("photocraft-model-verify".into()).spawn(move || {
                    let source = verify(model);
                    *inbox.lock().unwrap_or_else(PoisonError::into_inner) = Some((epoch, source));
                    ctx.request_repaint();
                });
            }
        }
        self.refresh(self.source.is_some());
    }

    fn refresh(&mut self, installed: bool) {
        let mut state = self.lock();
        if !matches!(state.phase, Phase::Downloading { .. }) {
            let phase = if installed { Phase::Installed } else { Phase::Idle };
            let changed = state.phase != phase;
            state.phase = phase;
            drop(state);
            if changed {
                self.confirm_remove = false;
            }
        }
    }

    fn start_with<F>(&mut self, download: F) -> bool
    where
        F: FnOnce(Model, &dyn Fn(u64, u64), &dyn Fn() -> bool) -> Result<PathBuf, MlError> + Send + 'static,
    {
        {
            let mut state = self.lock();
            if !matches!(state.phase, Phase::Idle) {
                return false;
            }
            state.phase = Phase::Downloading { done: 0, total: self.model.size_bytes() };
            state.error = None;
            self.cancel.store(false, Ordering::Relaxed);
        }
        self.confirm_remove = false;
        let state = Arc::clone(&self.state);
        let cancel = Arc::clone(&self.cancel);
        let model = self.model;
        // Builder reports thread creation failure instead of panicking on resource exhaustion.
        if let Err(error) = std::thread::Builder::new().name("photocraft-model-download".into()).spawn(move || {
            let progress = |done, total| {
                state.lock().unwrap_or_else(PoisonError::into_inner).phase = Phase::Downloading { done, total };
            };
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| download(model, &progress, &|| cancel.load(Ordering::Relaxed))));
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            state.stale = true;
            match result {
                Ok(Ok(_)) => state.phase = Phase::Installed,
                Ok(Err(MlError::Cancelled)) => state.phase = Phase::Idle,
                Ok(Err(error)) => {
                    state.phase = Phase::Idle;
                    state.error = Some(error.to_string());
                }
                Err(_) => {
                    state.phase = Phase::Idle;
                    state.error = Some(tl!("Model download worker failed.").to_string());
                }
            }
        }) {
            let mut state = self.lock();
            state.phase = Phase::Idle;
            state.error = Some(error.to_string());
        }
        true
    }

    fn cancel(&self) {
        if self.active() {
            // Keep Downloading until the worker exits: a retry must not race the old install.
            self.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// The first click arms confirmation. The second performs the local removal.
    fn remove_with(&mut self, remove: impl FnOnce(Model) -> Result<(), MlError>) {
        if !matches!(self.lock().phase, Phase::Installed) {
            return;
        }
        if !self.confirm_remove {
            self.confirm_remove = true;
            return;
        }
        self.confirm_remove = false;
        let result = remove(self.model);
        let mut state = self.lock();
        match result {
            Ok(()) => {
                state.phase = Phase::Idle;
                state.error = None;
                state.stale = true;
            }
            Err(error) => state.error = Some(error.to_string()),
        }
    }
}

/// The id of the page in the Settings window.
pub(super) const PAGE: &str = "aiModels";

/// The check of a model's files against their published SHA-256, which runs off the UI thread.
type Verify = fn(Model) -> Option<Source>;

fn verify_files(model: Model) -> Option<Source> {
    photocraft_ml::model_location(model).map(|l| l.source)
}

pub(super) struct Runtime {
    rows: Vec<ModelJob>,
    verify: Option<Verify>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self { rows: Model::ALL.into_iter().map(ModelJob::new).collect(), verify: Some(verify_files) }
    }
}

impl Runtime {
    pub(super) fn repaint_while_active(&self, ctx: &egui::Context) {
        if self.rows.iter().any(ModelJob::active) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

pub(super) fn privacy(ui: &mut egui::Ui) {
    Text::new(tl!("Models are optional and run entirely on this computer. Downloading fetches the model file from Hugging Face; no images or documents are ever uploaded. Without a model, Select Subject, Remove Background and Remove Subject use the built-in (non-AI) methods.").to_string()).show(ui);
}

/// A row's title. The full BiRefNet's is in Title Case (and English only, like SAM 3's); the older rows keep the
/// label the error messages use.
fn title(model: Model) -> &'static str {
    match model {
        Model::Birefnet => tl!("Subject Segmentation (Full BiRefNet)"),
        other => tl!(other.label()),
    }
}

fn powers(model: Model) -> &'static str {
    match model {
        Model::Birefnet | Model::BirefnetLite => tl!("Select Subject, Remove Background"),
        Model::Lama => tl!("Remove Subject"),
        Model::Sam3 => tl!("Selection by click or by text"),
    }
}

/// Where an installed model was found, as the row shows it.
fn place(source: Source) -> &'static str {
    match source {
        Source::Shared => tl!("Shared Folder"),
        Source::Custom => tl!("Custom Folder"),
        Source::Old => tl!("Old PhotoCraft Folder (read only)"),
    }
}

/// The second click of Remove. A model in the shared folder (`ArtCraft/models`) belongs to every ArtCraft app
/// (`lama/big-lama.pt` is LightCraft's fill too), so the button says it is removed for all of them.
fn confirm_remove_label(source: Option<Source>) -> &'static str {
    if source == Some(Source::Shared) { tl!("Remove for Every ArtCraft App?") } else { tl!("Confirm remove") }
}

/// Megabytes with one decimal, as the size column shows them.
fn mb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_000_000.0)
}

fn progress_fraction(done: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { (done as f64 / total as f64).clamp(0.0, 1.0) as f32 }
}

/// The AI Models page: the privacy note, the two engine choices (written to the draft like any row), the macOS
/// Vision row and one row per downloadable model.
pub(super) fn page(ui: &mut egui::Ui, runtime: &mut Runtime, draft: &mut SettingsDraft) {
    privacy(ui);
    for (key, label, salt) in [
        ("tools.selectSubjectEngine", tl!("Select Subject Engine"), "ai-subject-engine"),
        ("tools.objectSelectionEngine", tl!("Object Selection Engine"), "ai-object-engine"),
    ] {
        let current: String = draft.get(key).unwrap_or_else(|| "auto".into());
        if let Some(next) = super::custom_rows::choose(ui, label, salt, current, &super::custom_rows::choices_of(key)) {
            draft.set(key, &next);
        }
    }
    show(ui, runtime);
}

/// Whether this computer has the macOS Vision cutout (Mac only). Asked once per app run: the page draws every frame.
fn vision_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        #[cfg(target_os = "macos")]
        {
            photocraft_macvision::available()
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    })
}

pub(super) fn show(ui: &mut egui::Ui, runtime: &mut Runtime) {
    show_with(ui, runtime, photocraft_ml::model_source);
}

/// The macOS Vision row: built into the system, so it has no download.
fn vision_row(ui: &mut egui::Ui) {
    ui.separator();
    Row::new().show(ui, |ui, _| {
        Text::new(tl!("macOS (Apple Vision, Mac only)").to_string()).role(TypeRole::BodyStrong).show(ui);
        Text::new((if vision_available() { tl!("Built in") } else { tl!("Not available on this computer") }).to_string()).role(TypeRole::Caption).show(ui);
    });
    Text::new(tl!("Select Subject, Remove Background").to_string()).show(ui);
}

fn show_with(ui: &mut egui::Ui, runtime: &mut Runtime, found: impl Fn(Model) -> Option<Source>) {
    vision_row(ui);
    for row in &mut runtime.rows {
        row.update(ui.ctx(), &found, runtime.verify);
        let state = row.lock().clone();
        ui.push_id(row.model, |ui| {
            ui.separator();
            Row::new().show(ui, |ui, _| {
                Text::new(title(row.model).to_string()).role(TypeRole::BodyStrong).show(ui);
                if !matches!(state.phase, Phase::Downloading { .. }) {
                    Text::new((if state.phase == Phase::Installed { tl!("Installed") } else { tl!("Not installed") }).to_string())
                        .role(TypeRole::Caption)
                        .show(ui);
                }
            });
            Text::new(powers(row.model).to_string()).show(ui);
            let size = mb(row.model.size_bytes());
            let detail = crate::i18n::fmt(tl!("{size} MB · {licence}"), &[("size", &size), ("licence", row.model.licence())]);
            Text::new(detail).role(TypeRole::Caption).show(ui);
            if let (Phase::Installed, Some(source)) = (&state.phase, row.source) {
                Text::new(crate::i18n::fmt(tl!("Found in: {place}"), &[("place", place(source))])).role(TypeRole::Caption).show(ui);
            }
            // The shared folder the model lives in, or goes to when it is downloaded (SAM 3 without its files shows its own below).
            if (row.model.downloadable() || state.phase == Phase::Installed)
                && let Some(dir) = photocraft_ml::install_dir(row.model)
            {
                let folder = dir.display().to_string();
                Text::new(crate::i18n::fmt(tl!("Folder: {folder}"), &[("folder", &folder)])).role(TypeRole::Caption).show(ui);
            }
            match state.phase {
                // No public download (SAM 3): say where the files go instead of a Download button.
                Phase::Idle if !row.model.downloadable() => {
                    Text::new(tl!("No public download. Put these files in the folder below:").to_string()).show(ui);
                    Text::new(row.model.files().iter().map(|f| f.name).collect::<Vec<_>>().join(", ")).role(TypeRole::Caption).show(ui);
                    let folder = photocraft_ml::install_dir(row.model).map_or_else(|| tl!("The models folder").to_string(), |d| d.display().to_string());
                    Text::new(folder).role(TypeRole::Caption).show(ui);
                }
                Phase::Idle => {
                    if Button::new(tl!("Download")).show(ui).clicked() {
                        row.start_with(photocraft_ml::download);
                    }
                }
                Phase::Downloading { done, total } => {
                    let fraction = progress_fraction(done, total);
                    let progress = crate::i18n::fmt(
                        tl!("{done} / {total} MB ({percent}%)"),
                        &[("done", &mb(done)), ("total", &mb(total)), ("percent", &format!("{:.0}", fraction * 100.0))],
                    );
                    ui.add(egui::ProgressBar::new(fraction).text(progress));
                    let cancelling = row.cancel.load(Ordering::Relaxed);
                    if Button::new(if cancelling { tl!("Cancelling…") } else { tl!("Cancel") }).enabled(!cancelling).show(ui).clicked() {
                        row.cancel();
                    }
                }
                // The old folder is read only: nothing there can be removed from this page. Files put
                // there by hand (SAM 3, no public download) are not removed either: they may be the only copy.
                Phase::Installed if row.source == Some(Source::Old) || !row.model.downloadable() => {}
                Phase::Installed => {
                    Row::new().show(ui, |ui, _| {
                        if Button::new(if row.confirm_remove { confirm_remove_label(row.source) } else { tl!("Remove") }).show(ui).clicked() {
                            row.remove_with(photocraft_ml::remove);
                        }
                        if row.confirm_remove && Button::new(tl!("Cancel")).show(ui).clicked() {
                            row.confirm_remove = false;
                        }
                    });
                }
            }
            if let Some(error) = &state.error {
                Text::new(error.clone()).tone(Tone::Bad).show(ui);
            }
        });
    }
    runtime.repaint_while_active(ui.ctx());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Instant;

    /// The models PhotoCraft can download (SAM 3, put in its folder by hand, is not one).
    fn downloadable() -> impl Iterator<Item = Model> {
        Model::ALL.into_iter().filter(|m| m.downloadable())
    }

    fn wait_for(job: &ModelJob, predicate: impl Fn(&State) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !predicate(&job.lock()) {
            assert!(Instant::now() < deadline, "worker did not settle: {:?}", job.lock());
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn start_progress_double_start_and_success() {
        let mut job = ModelJob::new(Model::BirefnetLite);
        let (tx, rx) = mpsc::channel();
        let ui_thread = std::thread::current().id();
        assert!(job.start_with(move |model, progress, _| {
            assert_ne!(std::thread::current().id(), ui_thread);
            assert_eq!(model, Model::BirefnetLite);
            progress(25, 100);
            rx.recv_timeout(Duration::from_secs(10)).unwrap();
            Ok(PathBuf::from("fake-model"))
        }));
        wait_for(&job, |s| s.phase == Phase::Downloading { done: 25, total: 100 });
        assert!(!job.start_with(|_, _, _| panic!("duplicate worker")));
        job.refresh(false);
        assert!(job.active());
        tx.send(()).unwrap();
        wait_for(&job, |s| s.phase == Phase::Installed);
        assert!(!job.start_with(|_, _, _| panic!("already installed")));
    }

    #[test]
    fn cancellation_is_observed_and_retry_waits_for_worker_exit() {
        let mut job = ModelJob::new(Model::Lama);
        let (tx, rx) = mpsc::channel();
        assert!(job.start_with(move |_, _, cancel| {
            rx.recv_timeout(Duration::from_secs(10)).unwrap();
            assert!(cancel());
            Err(MlError::Cancelled)
        }));
        job.cancel();
        assert!(job.active());
        assert!(!job.start_with(|_, _, _| panic!("old worker still running")));
        tx.send(()).unwrap();
        wait_for(&job, |s| s.phase == Phase::Idle);
        assert!(job.lock().error.is_none());
        assert!(job.start_with(|_, _, cancel| {
            assert!(!cancel(), "new worker resets the cancellation flag");
            Ok(PathBuf::from("fake-model"))
        }));
        wait_for(&job, |s| s.phase == Phase::Installed);
    }

    #[test]
    fn errors_are_inline_state_and_retry_clears_them() {
        for message in ["network failure", "checksum mismatch"] {
            let mut job = ModelJob::new(Model::Lama);
            job.start_with(move |_, _, _| Err(MlError::Download(message.into())));
            wait_for(&job, |s| s.error.is_some());
            assert!(job.lock().error.as_ref().unwrap().contains(message));
            job.refresh(false);
            assert!(job.lock().error.is_some(), "presence refresh preserves the error");
            job.start_with(|_, _, _| Ok(PathBuf::from("fake-model")));
            wait_for(&job, |s| s.phase == Phase::Installed);
            assert!(job.lock().error.is_none());
        }
    }

    #[test]
    fn remove_requires_confirmation_and_reports_failure() {
        let mut job = ModelJob::new(Model::Lama);
        job.remove_with(|_| panic!("absent model"));
        job.refresh(true);
        job.remove_with(|_| panic!("first click must only ask"));
        assert!(job.confirm_remove);
        job.remove_with(|_| Err(MlError::Download("permission denied".into())));
        assert!(!job.confirm_remove);
        assert_eq!(job.lock().phase, Phase::Installed);
        assert!(job.lock().error.as_ref().unwrap().contains("permission denied"));
        job.remove_with(|_| panic!("confirmation must be requested again"));
        job.remove_with(|model| {
            assert_eq!(model, Model::Lama);
            Ok(())
        });
        assert_eq!(job.lock().phase, Phase::Idle);
        assert!(job.lock().error.is_none());
    }

    /// The page answers from its last look at the folders, and looks again once a download or Remove has ended, so a
    /// removed model says Not installed and a downloaded one says Installed.
    #[test]
    fn the_page_looks_at_the_folders_once_and_again_after_a_download_or_remove() {
        use std::sync::atomic::AtomicUsize;
        let (looks, on_disk) = (AtomicUsize::new(0), AtomicBool::new(true));
        let found = |_| {
            looks.fetch_add(1, Ordering::Relaxed);
            on_disk.load(Ordering::Relaxed).then_some(Source::Shared)
        };
        let ctx = egui::Context::default();
        let mut job = ModelJob::new(Model::Lama);
        for _ in 0..3 {
            job.update(&ctx, found, None);
        }
        assert_eq!(job.lock().phase, Phase::Installed);
        assert_eq!(looks.load(Ordering::Relaxed), 1, "frames after the first answer from the last look");
        // Remove: the folders are looked at again and now hold nothing.
        on_disk.store(false, Ordering::Relaxed);
        job.remove_with(|_| Ok(()));
        job.remove_with(|_| Ok(()));
        job.update(&ctx, found, None);
        assert_eq!((job.lock().phase.clone(), job.source), (Phase::Idle, None));
        // Download: the same, with the model on disk again.
        on_disk.store(true, Ordering::Relaxed);
        assert!(job.start_with(|_, _, _| Ok(PathBuf::from("fake-model"))));
        wait_for(&job, |s| s.stale);
        job.update(&ctx, found, None);
        assert_eq!((job.lock().phase.clone(), job.source), (Phase::Installed, Some(Source::Shared)));
        // A SHA-256 check that finds the files wrong takes the row back to Not installed, off the UI thread.
        let mut job = ModelJob::new(Model::Lama);
        job.update(&ctx, |_| Some(Source::Shared), Some(|_| None));
        let deadline = Instant::now() + Duration::from_secs(10);
        while job.lock().phase != Phase::Idle {
            assert!(Instant::now() < deadline, "the check did not report");
            std::thread::sleep(Duration::from_millis(1));
            job.update(&ctx, |_| panic!("no new look"), None);
        }
    }

    #[test]
    fn separate_models_run_concurrently_and_survive_closing_preferences() {
        let mut app = crate::PhotocraftApp::new(photocraft_engine::Session::new(), Default::default());
        super::super::open_preferences(&mut app, "aiModels");
        let shared = std::sync::Arc::clone(&app.prefs_rt.ai_models);
        let mut releases = Vec::new();
        for row in &mut shared.lock().unwrap().rows {
            let (tx, rx) = mpsc::channel();
            releases.push(tx);
            assert!(row.start_with(move |_, _, cancel| {
                rx.recv_timeout(Duration::from_secs(10)).unwrap();
                assert!(!cancel());
                Ok(PathBuf::from("fake-model"))
            }));
        }
        // Closing the window leaves the downloads running.
        use craft::ui::dialog::StackDialog as _;
        let id = app.framework.dialogs.get::<super::super::dialogs::PrefsDialog>().map(|d| d.id()).unwrap();
        app.framework.dialogs.cancel_by_id(&egui::Context::default(), id);
        assert!(shared.lock().unwrap().rows.iter().all(ModelJob::active));
        super::super::open_preferences(&mut app, "aiModels");
        for tx in releases {
            tx.send(()).unwrap();
        }
        for row in &shared.lock().unwrap().rows {
            wait_for(row, |s| s.phase == Phase::Installed);
        }
    }

    #[test]
    fn progress_handles_unknown_or_oversized_totals() {
        assert_eq!(progress_fraction(5, 0), 0.0);
        assert_eq!(progress_fraction(25, 100), 0.25);
        assert_eq!(progress_fraction(u64::MAX, 10), 1.0);
    }

    #[test]
    fn section_renders_without_downloads_or_model_files() {
        let mut runtime = Runtime::default();
        let mut harness = egui_kittest::Harness::new_ui(|ui| {
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::PhotocraftApp::setup_context(ui.ctx(), Default::default());
                return;
            }
            privacy(ui);
            show_with(ui, &mut runtime, |_| None);
        });
        harness.run_steps(2);
        use egui_kittest::kittest::Queryable;
        assert_eq!(harness.get_all_by_label("Download").count(), downloadable().count());
        assert_eq!(harness.get_all_by_label("Not installed").count(), Model::ALL.len());
        for model in Model::ALL {
            harness.get_by_label(title(model));
        }
    }

    #[test]
    fn dynamic_labels_are_translated_in_complete_languages() {
        for lang in crate::i18n::Lang::all().filter(|lang| lang.complete_menus()) {
            // SAM 3 (the fork's) and the full BiRefNet are English only.
            for label in std::iter::once("AI Models").chain(downloadable().filter(|m| *m != Model::Birefnet).map(Model::label)) {
                assert!(crate::i18n::has(lang, label), "{}: missing {label}", lang.code());
            }
        }
    }

    #[test]
    fn progress_and_failure_render_inline_without_network() {
        let mut runtime = Runtime::default();
        let first = runtime.rows.first_mut().unwrap();
        first.lock().phase = Phase::Downloading { done: 52_000_000, total: 208_000_000 };
        let second = runtime.rows.last_mut().unwrap();
        second.lock().error = Some("checksum mismatch".into());
        let mut harness = egui_kittest::Harness::new_ui(|ui| {
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::PhotocraftApp::setup_context(ui.ctx(), Default::default());
                return;
            }
            show_with(ui, &mut runtime, |_| None);
        });
        harness.run_steps(2);
        use egui_kittest::kittest::Queryable;
        harness.get_by_label("52.0 / 208.0 MB (25%)");
        harness.get_by_label("Cancel");
        harness.get_by_label("checksum mismatch");
    }

    /// Renders every row as installed in the folder `found` names; returns the harness.
    fn installed_page(found: impl Fn(Model) -> Option<Source> + 'static) -> egui_kittest::Harness<'static> {
        let mut runtime = Runtime { verify: None, ..Runtime::default() };
        let mut harness = egui_kittest::Harness::new_ui(move |ui| {
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::PhotocraftApp::setup_context(ui.ctx(), Default::default());
                return;
            }
            show_with(ui, &mut runtime, &found);
        });
        harness.run_steps(2);
        harness
    }

    #[test]
    fn an_installed_model_says_which_folder_it_was_found_in() {
        use egui_kittest::kittest::Queryable;
        let harness = installed_page(|model| Some(if model == Model::Lama { Source::Shared } else { Source::Custom }));
        harness.get_by_label("Found in: Shared Folder");
        assert_eq!(harness.get_all_by_label("Found in: Custom Folder").count(), Model::ALL.len() - 1);
        assert_eq!(harness.get_all_by_label("Remove").count(), downloadable().count());
        assert_eq!(harness.query_all_by_label("Download").count(), 0);
    }

    #[test]
    fn removing_a_shared_model_says_it_goes_for_every_artcraft_app() {
        use egui_kittest::kittest::Queryable;
        assert_eq!(confirm_remove_label(Some(Source::Shared)), "Remove for Every ArtCraft App?");
        assert_eq!(confirm_remove_label(Some(Source::Custom)), "Confirm remove");
        // On the page: the first click only asks, and the asking button names every app.
        let mut runtime = Runtime { verify: None, ..Runtime::default() };
        for row in &mut runtime.rows {
            row.lock().phase = Phase::Installed;
            row.confirm_remove = true;
        }
        let mut harness = egui_kittest::Harness::new_ui(move |ui| {
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::PhotocraftApp::setup_context(ui.ctx(), Default::default());
                return;
            }
            show_with(ui, &mut runtime, |_| Some(Source::Shared));
        });
        harness.run_steps(2);
        assert_eq!(harness.get_all_by_label("Remove for Every ArtCraft App?").count(), downloadable().count());
        assert_eq!(harness.query_all_by_label("Confirm remove").count(), 0);
    }

    #[test]
    fn every_downloadable_model_shows_its_folder() {
        use egui_kittest::kittest::Queryable;
        let harness = installed_page(|_| None);
        // Where the folder is depends on this computer's home folder; every downloadable model names its own.
        for model in downloadable() {
            if let Some(dir) = photocraft_ml::install_dir(model) {
                harness.get_by_label(&format!("Folder: {}", dir.display()));
            }
        }
        // SAM 3 without its files shows where to put them instead, and with them shows its folder like the others.
        assert_eq!(harness.query_all_by_label_contains("Folder: ").count(), downloadable().count());
        let installed = installed_page(|_| Some(Source::Shared));
        assert_eq!(installed.query_all_by_label_contains("Folder: ").count(), Model::ALL.len());
    }

    #[test]
    fn sam3_says_where_to_put_its_files_and_is_never_removed_from_here() {
        use egui_kittest::kittest::Queryable;
        let page = installed_page(|_| None);
        page.get_by_label("No public download. Put these files in the folder below:");
        page.get_by_label("model.safetensors, vocab.json, merges.txt");
        assert_eq!(page.get_all_by_label("Download").count(), Model::ALL.len() - 1, "no Download button for SAM 3");
        let page = installed_page(|_| Some(Source::Shared));
        assert_eq!(page.query_all_by_label("Remove").count(), Model::ALL.len() - 1, "no Remove button for SAM 3");
        assert_eq!(page.query_all_by_label("No public download. Put these files in the folder below:").count(), 0);
    }

    #[test]
    fn a_model_in_the_old_folder_is_shown_read_only_without_remove() {
        use egui_kittest::kittest::Queryable;
        let harness = installed_page(|_| Some(Source::Old));
        assert_eq!(harness.get_all_by_label("Found in: Old PhotoCraft Folder (read only)").count(), Model::ALL.len());
        assert_eq!(harness.query_all_by_label("Remove").count(), 0);
    }
}
