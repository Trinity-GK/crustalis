use laravel::model::model;
use laravel::time::Timestamp;
use ts_rs::TS;

/// A folder in the media library. Folders nest through `parent_id`; `None` is the top level.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct MediaFolder {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub name: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl MediaFolder {
    /// Every folder, by name. Libraries hold dozens of folders, not thousands, so the tree is
    /// worked out in memory.
    pub async fn tree() -> laravel::Result<Vec<Self>> {
        Self::query().order_by(Self::name.asc()).get().await
    }

    /// The folder and every folder inside it, at any depth.
    pub fn with_descendants(id: u64, folders: &[Self]) -> Vec<u64> {
        let mut found = vec![id];
        let mut index = 0;
        while let Some(&current) = found.get(index) {
            found.extend(folders.iter().filter(|f| f.parent_id == Some(current)).map(|f| f.id));
            index += 1;
        }
        found
    }

    /// Whether `parent` already holds a folder called `name` (ignoring case), other than `except`.
    pub fn name_taken(folders: &[Self], parent: Option<u64>, name: &str, except: Option<u64>) -> bool {
        folders
            .iter()
            .any(|f| f.parent_id == parent && Some(f.id) != except && f.name.to_lowercase() == name.to_lowercase())
    }
}
