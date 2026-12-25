//! Suggest a free project title in the selected folder.
use longhand_core::filename::project_folder;
pub(super) fn next_untitled_project(base: &std::path::Path) -> (std::path::PathBuf, String) {
    std::iter::once("Untitled Novel".to_owned())
        .chain((2..).map(|n| format!("Untitled Novel {n}")))
        .map(|title| (project_folder(base.join(&title)), title))
        .find(|(path, _)| path.symlink_metadata().is_err())
        .expect("some number is free")
}

#[cfg(test)]
mod tests {
    use super::next_untitled_project;

    #[test]
    fn quick_start_numbers_the_title_before_the_folder_suffix() {
        let dir = tempfile::tempdir().unwrap();
        let (first, title) = next_untitled_project(dir.path());
        assert_eq!(title, "Untitled Novel");
        assert_eq!(first, dir.path().join("Untitled Novel.longhand"));
        std::fs::create_dir(first).unwrap();
        let (second, title) = next_untitled_project(dir.path());
        assert_eq!(title, "Untitled Novel 2");
        assert_eq!(second, dir.path().join("Untitled Novel 2.longhand"));
    }
}
