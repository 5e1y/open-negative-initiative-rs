//! What the paper profiles' sheet asks of the world: a page, a file, the browser, the Trash.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

pub(crate) type Fetch = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;
pub type Download = Arc<dyn Fn(&str, &Path) -> Result<PathBuf, String> + Send + Sync>;

/// What the sheet asks of the world: a page, a file, the browser, the Trash. A check gives its own.
#[derive(Clone)]
pub struct Web {
    pub fetch: Fetch,
    pub download: Download,
    pub open: Rc<dyn Fn(&str)>,
    pub discard: Rc<dyn Fn(&Path) -> std::io::Result<()>>,
}

impl Web {
    pub fn system() -> Web {
        Web {
            fetch: Arc::new(crate::web::text),
            download: Arc::new(crate::web::download),
            open: Rc::new(crate::system::open_url),
            discard: Rc::new(crate::system::trash),
        }
    }
}
