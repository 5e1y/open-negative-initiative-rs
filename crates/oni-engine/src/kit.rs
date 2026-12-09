//! The person's Kit on The Lens DB, as every window keeps it: which service it asks, where its token lies, the words a
//! piece is shown with, the sign-in's landing page and the EXIF the Kit completes.

pub mod facts;
pub mod landing;
pub mod vault;
pub mod words;

/// Which The Lens DB the Kit asks.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum TldbSite {
    /// No token read and nothing asked: Connect opens nothing.
    #[default]
    None,
    /// thelensdb.com, its token in the system's keychain.
    Real,
    /// A simulated service at this loopback address, its worthless token in the support folder.
    Simulated(String),
}

impl TldbSite {
    /// The app's own: `ONI_TLDB=fake` starts the simulated service for the run, keeping its accounts in the
    /// support folder and taking its `tldb-catalogue.json` when present; a loopback address names one running.
    pub fn launch(support: &std::path::Path) -> TldbSite {
        match std::env::var("ONI_TLDB") {
            Ok(v) if v == "fake" => {
                let fake = FAKE.get_or_init(|| {
                    let file = support.join("tldb-catalogue.json");
                    let catalogue = file.exists().then(|| oni_tldb::fake::read_catalogue(&file)).and_then(|read| {
                        read.map_err(|e| crate::timing::line(&format!("tldb: the simulated catalogue is unreadable: {e}"))).ok()
                    });
                    let setup = oni_tldb::fake::Setup { catalogue, kept: Some(support.join("tldb-fake.json")), ..Default::default() };
                    oni_tldb::fake::start_with(setup).map_err(|e| crate::timing::line(&format!("tldb: the simulated service does not start: {:?}", e.kind()))).ok()
                });
                fake.as_ref().map_or(TldbSite::None, |f| TldbSite::Simulated(f.site.clone()))
            }
            Ok(v) if v.starts_with("http://127.0.0.1:") => TldbSite::Simulated(v),
            _ => TldbSite::Real,
        }
    }

    /// `launch`'s simulated service alone, nothing asked of thelensdb.com whatever `ONI_TLDB` says: a bench's.
    pub fn simulated(support: &std::path::Path) -> TldbSite {
        match TldbSite::launch(support) {
            TldbSite::Real => TldbSite::None,
            site => site,
        }
    }

    /// The simulated service `launch` started, which a bench signs in on in the browser's place.
    pub fn simulated_service() -> Option<&'static oni_tldb::fake::Fake> {
        FAKE.get().and_then(Option::as_ref)
    }
}

/// The simulated service of `ONI_TLDB=fake`, one a run.
static FAKE: std::sync::OnceLock<Option<oni_tldb::fake::Fake>> = std::sync::OnceLock::new();
