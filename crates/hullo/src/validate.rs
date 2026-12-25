use crate::error::StartupError;
use crate::surfaces::Surfaces;
use std::collections::HashSet;

/// 启动期校验。装配结束后、开窗之前调用一次。
///
/// 只查“静态能查出来的错”：重复 id、悬空归属、互斥面冲突。
/// 运行期才有答案的事（池淘汰、宽度仲裁）不在这里。
pub fn validate(surfaces: &Surfaces) -> Result<(), StartupError> {
    let mut sidebar_ids = HashSet::new();
    for section in &surfaces.sidebar.sections {
        if !sidebar_ids.insert(section.id.clone()) {
            return Err(StartupError::DuplicateId {
                surface: "sidebar",
                id: section.id.clone(),
            });
        }
        let mut row_ids = HashSet::new();
        for row in section.rows() {
            if !row_ids.insert(row.id.clone()) {
                return Err(StartupError::DuplicateId {
                    surface: "sidebar",
                    id: row.id.clone(),
                });
            }
        }
    }

    let mut content_ids = HashSet::new();
    for entry in surfaces.content.ids() {
        if !content_ids.insert(entry.clone()) {
            return Err(StartupError::DuplicateId {
                surface: "content",
                id: entry.clone(),
            });
        }
    }

    let mut detail_ids = HashSet::new();
    for entry in surfaces.detail.entries() {
        if !detail_ids.insert(entry.id.clone()) {
            return Err(StartupError::DuplicateId {
                surface: "detail",
                id: entry.id.clone(),
            });
        }
        if let Some(owner) = &entry.owner {
            if !content_ids.contains(owner) {
                return Err(StartupError::DanglingRef {
                    from: "detail",
                    field: "owner",
                    id: owner.clone(),
                    target: "content",
                });
            }
        }
    }

    for entry in surfaces.toolbar.entries() {
        if let Some(owner) = &entry.owner {
            if !detail_ids.contains(owner) {
                return Err(StartupError::DanglingRef {
                    from: "toolbar",
                    field: "owner",
                    id: owner.clone(),
                    target: "detail",
                });
            }
        }
    }

    for row in surfaces.settings.all_rows() {
        if let Some(page) = &row.page {
            if surfaces.settings.page_of(page.as_str()).is_none() {
                return Err(StartupError::DanglingRef {
                    from: "settings",
                    field: "page",
                    id: page.clone(),
                    target: "settings",
                });
            }
        }
    }

    Ok(())
}
